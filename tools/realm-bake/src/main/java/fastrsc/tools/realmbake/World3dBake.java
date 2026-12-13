package fastrsc.tools.realmbake;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import openrsc.gamedata.ServerConf;
import openrsc.mapbake.WorldBake;

/**
 * A realm's 3D world for its map bake (web's {@code map3d}): map-bake's {@link WorldBake#bake3d}, which {@link RealmBake}
 * takes in place of exporting the world again ({@code --world3d}). It reads the client's cache, the conf tree and the
 * realm's landscape, and neither the NPC spawns nor the server, so it is baked again only when one of those changes.
 *
 * <pre>
 * java -cp … fastrsc.tools.realmbake.World3dBake --out &lt;dir&gt; --data-root &lt;dir&gt; --conf &lt;realm conf&gt;
 *     --client-cache &lt;dir&gt; --key &lt;key&gt;
 * </pre>
 *
 * Several realms' arguments, separated by {@link RealmBake#AND}, bake all at once, each in a JVM of its own. Exits 0 when
 * baked or already current, 2 on arguments it cannot use, 1 when the bake failed.
 */
public final class World3dBake {

    private static final List<String> OPTIONS = List.of("--out", "--data-root", "--conf", "--client-cache", "--key");

    private World3dBake() {}

    public static void main(String[] args) {
        List<List<String>> realms = RealmBake.realms(args);
        if (realms.size() > 1) {
            int code;
            try {
                code = RealmBake.each(World3dBake.class, realms);
            } catch (Exception e) {
                System.err.println("3D world bake: the bakes failed");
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
            System.err.println("3D world bake: " + e.getMessage());
            System.err.println("usage: World3dBake " + String.join(" <…> ", OPTIONS) + " <…>");
            System.exit(2);
            return;
        }
        try {
            Path dataRoot = o.get("--data-root");
            Path realmConf = dataRoot.resolve(o.get("--conf"));
            if (!Files.isRegularFile(realmConf)) {
                throw new IllegalArgumentException("no file " + realmConf);
            }
            WorldBake.Inputs in = new WorldBake.Inputs(o.get("--key").toString(),
                    ServerConf.at(dataRoot.resolve("conf/server")), realmConf, o.get("--client-cache"), null, null);
            Path out = o.get("--out");
            if (WorldBake.isCurrent3d(out, in)) {
                System.out.println("already baked: " + out + " holds the 3D world of these inputs");
            } else {
                WorldBake.bake3d(in, out, System.out::println);
            }
        } catch (Exception e) {
            System.err.println("3D world bake: the bake failed");
            e.printStackTrace();
            System.exit(1);
            return;
        }
        // The 3D world's renderer leaves threads of its own behind.
        System.exit(0);
    }
}
