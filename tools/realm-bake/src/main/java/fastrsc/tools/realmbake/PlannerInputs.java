package fastrsc.tools.realmbake;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import openrsc.gamedata.ServerConf;
import openrsc.mapbake.WorldBake;

/**
 * What a realm's hosted planner files are made of, as its bake makes them ({@link NavFiles#add}): its walker file, its
 * ground's overlay and its sites, into a folder as {@code <key>.in-walk}, {@code <key>.in-overlay} and {@code
 * <key>.in-sites} ({@link PlannerFiles#INPUTS}). Web's plannerFiles makes the files of them with the walker's tools before
 * the bake, which takes them ({@code RealmBake --planner-files}): a task of those inputs alone, which the build cache
 * keeps across the deployments that change the server's code but not the realm's walks.
 *
 * <pre>
 * java -cp … fastrsc.tools.realmbake.PlannerInputs --out &lt;dir&gt; --data-root &lt;dir&gt; --conf &lt;realm conf&gt;
 *     --key &lt;key&gt; --npc-spawns &lt;file.json&gt;
 * </pre>
 *
 * Several realms' arguments, each set after the last separated by {@link RealmBake#AND}, each in a JVM of its own. Exits
 * 0 when written, 2 on arguments it cannot use, 1 when it failed.
 */
public final class PlannerInputs {

    private static final List<String> OPTIONS = List.of("--out", "--data-root", "--conf", "--key", "--npc-spawns");

    private PlannerInputs() {}

    public static void main(String[] args) {
        List<List<String>> realms = RealmBake.realms(args);
        if (realms.size() > 1) {
            int code;
            try {
                code = RealmBake.each(PlannerInputs.class, realms);
            } catch (Exception e) {
                System.err.println("planner inputs: the realms failed");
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
                if (!o.containsKey(option)) {
                    throw new IllegalArgumentException("no " + option);
                }
            }
        } catch (IllegalArgumentException e) {
            System.err.println("planner inputs: " + e.getMessage());
            System.err.println("usage: PlannerInputs " + String.join(" <…> ", OPTIONS) + " <…>");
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
            String key = o.get("--key").toString();
            WorldBake.Inputs in =
                    new WorldBake.Inputs(key, ServerConf.at(dataRoot.resolve("conf/server")), realmConf, null, null, spawns);
            NavFiles.Loaded loaded = NavFiles.load(in, true);
            Path out = Files.createDirectories(o.get("--out"));
            NavFiles.writeWalk(loaded.data(), out.resolve(key + ".in-walk"));
            Files.write(out.resolve(key + ".in-overlay"), loaded.overlay());
            Files.write(out.resolve(key + ".in-sites"), PlannerFiles.sites(loaded.data()));
            System.out.println("planner inputs of " + key + ": " + out);
        } catch (Exception e) {
            System.err.println("planner inputs: failed");
            e.printStackTrace();
            System.exit(1);
            return;
        }
        System.exit(0);
    }
}
