package fastrsc.tools.realmbake;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import openrsc.gamedata.ServerConf;
import openrsc.mapbake.BakedTree;
import openrsc.mapbake.WorldBake;

/**
 * A realm's map bake for a deployment (web's {@code mapBake-<key>}): map-bake's bake of the realm ({@link WorldBake#bake}),
 * then the route planner the pages run, beside its files ({@link NavFiles}).
 *
 * <pre>
 * java -cp … fastrsc.tools.realmbake.RealmBake --out &lt;bake dir&gt; --data-root &lt;dir&gt; --conf &lt;realm conf&gt;
 *     [--client-cache &lt;dir&gt;] --key &lt;key&gt; --npc-spawns &lt;file.json&gt; --nav-web &lt;dir&gt;
 *     --lab-sprites &lt;lab-sprites.json&gt; --world-bundle &lt;dir&gt;
 * </pre>
 *
 * {@code --conf} is relative to the data root; {@code --nav-web} is rsc-map-renderer nav-web's build folder, holding
 * {@code nav.wasm} and {@code wasm-gc-module-runtime.js}; {@code --lab-sprites} lists the bot lab's sprite sheet
 * ({@link LabSprites}), baked with the 3D world; {@code --world-bundle} is the folder of the realm's world bundle
 * ({@code :sandbox}'s {@code WorldBundle}, its one {@code world-*.bundle}), which the lab boots the realm's world from
 * ({@link #WORLD_BUNDLE}). Exits 0 when baked or already current, 2 on arguments it
 * cannot use, 1 when the bake failed. Without {@code --client-cache}, the bake has no 3D world.
 */
public final class RealmBake {

    private static final List<String> OPTIONS =
            List.of(
            "--out", "--data-root", "--conf", "--client-cache", "--key", "--npc-spawns", "--nav-web", "--lab-sprites",
            "--world-bundle");

    /** Where the bake keeps the realm's world bundle, which the bot lab fetches from the realm's root. */
    public static final String WORLD_BUNDLE = "api/lab/world.bundle";

    /** The option a bake may go without: the client's cache, without which it has no 3D world. */
    private static final String OPTIONAL = "--client-cache";

    private RealmBake() {}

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
        Map<String, Path> o = new HashMap<>();
        try {
            for (int i = 0; i < args.length; i += 2) {
                if (!OPTIONS.contains(args[i]) || i + 1 >= args.length) {
                    throw new IllegalArgumentException("unknown argument " + args[i]);
                }
                o.put(args[i], Path.of(args[i + 1]));
            }
            for (String option : OPTIONS) {
                if (!o.containsKey(option) && !option.equals(OPTIONAL)) {
                    throw new IllegalArgumentException("no " + option);
                }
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
            Path labSprites = o.get("--lab-sprites");
            for (Path file : List.of(realmConf, spawns, labSprites)) {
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
                    spawns,
                    List.of(LabSprites.read(labSprites)));
            Path out = o.get("--out");
            BakedTree.Info before = BakedTree.info(out);
            WorldBake.bake(in, out, false, System.out::println);
            String keep = before == null ? null : before.hash();
            NavFiles.add(out, in, o.get("--nav-web"), keep, System.out::println);
            Rebake.add(out, java.util.Map.of(WORLD_BUNDLE, worldBundle(o.get("--world-bundle"))), keep, System.out::println);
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
