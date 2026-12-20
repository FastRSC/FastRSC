package fastrsc.tools.realmbake;

import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.Map;
import openrsc.gamedata.ServerConf;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.WorldProfile;
import openrsc.gamedata.landscape.LandscapeSource;
import openrsc.nav.Pathfinder;
import openrsc.nav.cache.NavCaches;
import openrsc.nav.walkfile.WalkFile;

/**
 * The bot lab's tests' routing file for a realm, as its bake has it under {@code api/nav/} ({@link NavFiles}): the
 * walker file, of the realm's conf on a data root, its NPCs as the data places them.
 *
 * <p>{@code LabNav <data root> <realm conf> <out dir> [<walker tools>]} writes {@code walk} into the folder, and with
 * the walker's tools the hosted planner's files of it ({@link PlannerFiles#HOSTED}: {@code cut}, {@code edges}, {@code
 * lbl}, {@code paid}, {@code sites}, {@code sitelist}), which the lab's bots route with.
 */
public final class LabNav {

    private LabNav() {}

    public static void main(String[] args) throws Exception {
        if (args.length != 3 && args.length != 4) {
            throw new IllegalArgumentException("LabNav <data root> <realm conf> <out dir> [<walker tools>]");
        }
        Path root = Path.of(args[0]);
        Path out = Path.of(args[2]);
        ServerConf conf = ServerConf.at(root.resolve("conf/server"));
        WorldProfile world = WorldProfile.fromConfFile(root.resolve(args[1]));
        ServerData data;
        byte[] overlay;
        try (LandscapeSource landscape = world.openLandscape(conf)) {
            data = ServerData.load(conf, world, landscape);
            overlay = PlannerFiles.overlay(landscape);
        }
        Files.createDirectories(out);
        Path walk = out.resolve("walk");
        try (OutputStream o = Files.newOutputStream(walk)) {
            WalkFile.of(data, Pathfinder.load(data, NavCaches.none())).write(o);
        }
        if (args.length == 4) {
            Path scratch = Files.createTempDirectory(out, ".hosted-");
            try {
                Map<String, Path> made = PlannerFiles.make(Path.of(args[3]), walk, overlay, PlannerFiles.scenery(data), scratch);
                for (String part : PlannerFiles.HOSTED) {
                    Files.move(made.get(part), out.resolve(part), StandardCopyOption.REPLACE_EXISTING);
                }
                // What the lab's tests check the bake's overlay against (the walker's own, scratch r4/overlay.py).
                Files.move(scratch.resolve("overlay.bin"), out.resolve("overlay"), StandardCopyOption.REPLACE_EXISTING);
            } finally {
                try (var left = Files.walk(scratch)) {
                    for (Path p : left.sorted(java.util.Comparator.reverseOrder()).toList()) {
                        Files.delete(p);
                    }
                }
            }
        }
    }
}
