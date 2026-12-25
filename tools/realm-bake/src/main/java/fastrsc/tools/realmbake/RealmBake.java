package fastrsc.tools.realmbake;

import static java.nio.charset.StandardCharsets.UTF_8;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.lang.management.ManagementFactory;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import openrsc.gamedata.ServerConf;
import openrsc.gamedata.WorldProfile;
import openrsc.mapbake.BakedTree;
import openrsc.mapbake.WorldBake;

/**
 * A realm's map bake for a deployment (web's {@code mapBake}): map-bake's bake of the realm ({@link WorldBake#bake}),
 * then the route planner the pages run, beside its files ({@link NavFiles}).
 *
 * <pre>
 * java -cp … fastrsc.tools.realmbake.RealmBake --out &lt;bake dir&gt; --data-root &lt;dir&gt; --conf &lt;realm conf&gt;
 *     [--client-cache &lt;dir&gt;] --key &lt;key&gt; --npc-spawns &lt;file.json&gt; --nav-web &lt;dir&gt;
 *     [--world-bundle &lt;dir&gt; --world-module &lt;dir&gt;] [--world3d &lt;dir&gt;] [--walker-tools &lt;dir&gt;]
 *     [--planner-files &lt;dir&gt;]
 * </pre>
 *
 * {@code --conf} is relative to the data root; {@code --nav-web} is rsc-map-renderer nav-web's build folder, holding
 * {@code nav.wasm} and {@code wasm-gc-module-runtime.js}. The bot lab runs the realm's world from the bake: {@code
 * --world-bundle} is the folder of its world bundle ({@code :sandbox}'s {@code WorldBundle}, its one {@code
 * world-*.bundle}), {@code --world-module} the folder of the world's module and its runtime ({@code :sandbox}'s {@code
 * world.wasm} and {@code world-runtime.js}); the bake adds what stands in the realm as the lab's bots read it ({@link
 * RulerWorld}). Exits 0 when baked or already current, 2 on arguments it cannot use, 1 when
 * the bake failed. Without {@code --client-cache}, the bake has no 3D world; without the lab's two, no lab. With {@code
 * --world3d}, the 3D world {@link World3dBake} baked of the same inputs into that folder, which the bake takes in place of
 * exporting it again. With {@code --walker-tools}, the folder of the walker's tools, the hosted planner's files of this
 * realm's walker file go beside it ({@link PlannerFiles}), made here: about a minute and 1.5 GB a realm, five on a
 * check's runner; with {@code --planner-files}, a folder the tools made them in beforehand from {@link PlannerInputs}'s
 * files, taken from there when they are of the same inputs.
 *
 * <p>Several realms' arguments, each set after the last separated by {@link #AND}, bake all at once, each in a JVM of its
 * own with this one's options ({@link #each}): web's {@code mapBake} bakes a deployment's realms so.
 */
public final class RealmBake {

    private static final List<String> OPTIONS =
            List.of(
            "--out", "--data-root", "--conf", "--client-cache", "--key", "--npc-spawns", "--nav-web",
            "--world-bundle", "--world-module", "--world3d", "--walker-tools", "--planner-files");

    /** Where the bake keeps the realm's world bundle, which the bot lab fetches from the realm's root. */
    public static final String WORLD_BUNDLE = "api/lab/world.bundle";
    /**
     * What the lab boots of the bundle: {@code {"conf": <the realm's conf, by its path in the bundle>, "landscape":
     * "authentic" | "custom"}}, the landscape its client's collision is of.
     */
    public static final String WORLD_JSON = "api/lab/world.json";
    /** The world's module and the runtime that loads it, which the lab runs the bundle in. */
    public static final String WORLD_MODULE = "api/lab/world.wasm";
    public static final String WORLD_RUNTIME = "api/lab/world-runtime.js";
    /** What stands in the realm as the lab's bots read it ({@link RulerWorld}): the hosted engine's placement. */
    public static final String WORLD_PLACEMENT = "api/lab/placement.tsv";

    /** The options a bake may go without: the client's cache, without which it has no 3D world. */
    private static final List<String> OPTIONAL =
            List.of("--client-cache", "--world-bundle", "--world-module", "--world3d", "--walker-tools",
                    "--planner-files");
    /** The lab's options, given both or neither. */
    private static final List<String> LAB = List.of("--world-bundle", "--world-module");

    /** Between one realm's arguments and the next's. */
    public static final String AND = "--and";

    private RealmBake() {}

    /** {@code args} split at each {@link #AND}. */
    static List<List<String>> realms(String[] args) {
        List<List<String>> out = new ArrayList<>();
        List<String> one = new ArrayList<>();
        for (String a : args) {
            if (a.equals(AND)) {
                out.add(one);
                one = new ArrayList<>();
            } else {
                one.add(a);
            }
        }
        out.add(one);
        return out;
    }

    /**
     * Bakes each realm's arguments in a JVM of its own, all at once, with this JVM's options and class path; each line
     * of a bake's output is printed with its realm's key before it. The worst exit code of the bakes.
     */
    static int each(Class<?> main, List<List<String>> realms) throws Exception {
        String java = Path.of(System.getProperty("java.home"), "bin", "java").toString();
        List<String> options = ManagementFactory.getRuntimeMXBean().getInputArguments();
        List<Process> bakes = new ArrayList<>();
        Runtime.getRuntime().addShutdownHook(new Thread(() -> bakes.forEach(Process::destroy)));
        List<Thread> readers = new ArrayList<>();
        List<String> keys = new ArrayList<>();
        for (List<String> args : realms) {
            int at = args.indexOf("--key");
            String key = at >= 0 && at + 1 < args.size() ? args.get(at + 1) : "realm " + (keys.size() + 1);
            List<String> command = new ArrayList<>(List.of(java));
            command.addAll(options);
            command.addAll(List.of("-cp", System.getProperty("java.class.path"), main.getName()));
            command.addAll(args);
            Process bake = new ProcessBuilder(command).redirectErrorStream(true).start();
            bakes.add(bake);
            keys.add(key);
            Thread reader = new Thread(() -> {
                try (BufferedReader lines = new BufferedReader(new InputStreamReader(bake.getInputStream(), UTF_8))) {
                    for (String line; (line = lines.readLine()) != null; ) {
                        System.out.println(key + ": " + line);
                    }
                } catch (IOException e) {
                    System.err.println(key + ": its output: " + e);
                }
            });
            reader.start();
            readers.add(reader);
        }
        int worst = 0;
        for (int i = 0; i < bakes.size(); i++) {
            int code = bakes.get(i).waitFor();
            readers.get(i).join();
            if (code != 0) {
                System.err.println("realm bake: " + keys.get(i) + " exited " + code);
                worst = Math.max(worst, code);
            }
        }
        return worst;
    }

    /** The one {@code world-*.bundle} in {@code dir}. */
    static Path worldBundle(Path dir) throws java.io.IOException {
        List<Path> found;
        try (var files = Files.list(dir)) {
            found = files.filter(f -> f.getFileName().toString().matches("world-[0-9a-f]+\\.bundle")).toList();
        }
        if (found.size() != 1) {
            throw new IllegalArgumentException(dir + " holds " + found.size() + " world bundles, not one");
        }
        return found.getFirst();
    }

    public static void main(String[] args) {
        List<List<String>> realms = realms(args);
        if (realms.size() > 1) {
            int code;
            try {
                code = each(RealmBake.class, realms);
            } catch (Exception e) {
                System.err.println("realm bake: the bakes failed");
                e.printStackTrace();
                code = 1;
            }
            System.exit(code);
            return;
        }
        Map<String, Path> o = new HashMap<>();
        try {
            for (int i = 0; i < args.length; i += 2) {
                if (!OPTIONS.contains(args[i]) || i + 1 >= args.length) {
                    throw new IllegalArgumentException("unknown argument " + args[i]);
                }
                o.put(args[i], Path.of(args[i + 1]));
            }
            for (String option : OPTIONS) {
                if (!o.containsKey(option) && !OPTIONAL.contains(option)) {
                    throw new IllegalArgumentException("no " + option);
                }
            }
            if (LAB.stream().filter(o::containsKey).count() == 1) {
                throw new IllegalArgumentException("the lab's " + LAB + " given both or neither");
            }
        } catch (IllegalArgumentException e) {
            System.err.println("realm bake: " + e.getMessage());
            System.err.println("usage: RealmBake " + String.join(" <…> ", OPTIONS) + " <…>");
            System.exit(2);
            return;
        }
        try {
            Path dataRoot = o.get("--data-root");
            Path realmConf = dataRoot.resolve(o.get("--conf"));
            Path spawns = o.get("--npc-spawns");
            for (Path file : List.of(realmConf, spawns)) {
                if (!Files.isRegularFile(file)) {
                    throw new IllegalArgumentException("no file " + file);
                }
            }
            WorldBake.Inputs in = new WorldBake.Inputs(
                    o.get("--key").toString(),
                    ServerConf.at(dataRoot.resolve("conf/server")),
                    realmConf,
                    o.get("--client-cache"),
                    null,
                    spawns);
            Path out = o.get("--out");
            BakedTree.Info before = BakedTree.info(out);
            WorldBake.bake(in, out, false, o.get("--world3d"), System.out::println);
            String keep = before == null ? null : before.hash();
            NavFiles.add(
                    out, in, o.get("--nav-web"), o.get("--walker-tools"), o.get("--planner-files"), keep,
                    System.out::println);
            if (o.containsKey("--world-bundle")) {
                Path world = Files.createTempFile("world", ".json");
                Path placement = Files.createTempFile("placement", ".tsv");
                try {
                    RulerWorld.write(dataRoot, o.get("--conf").toString(), placement);
                    String landscape = in.world().has(WorldProfile.Feature.CUSTOM_LANDSCAPE) ? "custom" : "authentic";
                    Files.writeString(world, "{\"conf\":\"" + o.get("--conf").toString().replace("\\", "/")
                            + "\",\"landscape\":\"" + landscape + "\"}\n");
                    Path module = o.get("--world-module");
                    Rebake.add(out, Map.of(WORLD_BUNDLE, worldBundle(o.get("--world-bundle")), WORLD_JSON, world,
                            WORLD_MODULE, module.resolve("world.wasm"), WORLD_RUNTIME, module.resolve("world-runtime.js"),
                            WORLD_PLACEMENT, placement), keep, System.out::println);
                } finally {
                    Files.deleteIfExists(world);
                    Files.deleteIfExists(placement);
                }
            }
        } catch (Exception e) {
            System.err.println("realm bake: the bake failed");
            e.printStackTrace();
            System.exit(1);
            return;
        }
        // The 3D world's renderer leaves threads of its own behind.
        System.exit(0);
    }
}
