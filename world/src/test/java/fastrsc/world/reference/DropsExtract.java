package fastrsc.world.reference;

import fastrsc.harness.replay.DataRoots;
import fastrsc.world.drops.NpcDrops;
import fastrsc.world.drops.NpcDropsFormat;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;
import java.util.Properties;
import java.util.jar.JarFile;
import java.util.zip.ZipEntry;

/**
 * Writes fastrsc's drop-table resource from the reference: {@code ./gradlew :world:extractDrops
 * -Pworld.referenceJar=<jar>}. {@code NpcDrops.load} reads only {@code want_openpk_points} and
 * {@code want_custom_quests} (NpcDrops.java:46-68), so the reference boots Uranium once per pair of them,
 * and its {@code World.npcDrops} is read by reflection ({@link ReferenceDrops}) and written as that pair's
 * section ({@link NpcDropsFormat}).
 */
public final class DropsExtract {

    private DropsExtract() {}

    public static void main(String[] args) throws Exception {
        Path out = Path.of(args[0]);
        Path jar = ReferenceWorld.jar();
        if (jar == null) {
            throw new IllegalArgumentException("no world.referenceJar");
        }
        StringBuilder b = new StringBuilder();
        b.append("# Upstream's NpcDrops after load() (constants/NpcDrops.java:46-68), which builds the tables in code:\n");
        b.append("# one section per want_openpk_points and want_custom_quests, the only settings it reads.\n");
        b.append("# fastrsc.world.drops.NpcDropsFormat describes the lines.\n");
        b.append("#\n");
        b.append("# Reference: git ").append(referenceGit(jar)).append(", jar sha256 ").append(DataRoots.sha256(jar)).append(".\n");
        b.append("# Extracted by fastrsc.world.reference.DropsExtract (./gradlew :world:extractDrops\n");
        b.append("# -Pworld.referenceJar=<jar>): the reference booted on uranium.conf once per pair of the two\n");
        b.append("# settings, its World.npcDrops read by reflection.\n");
        for (boolean openpk : new boolean[] {false, true}) {
            for (boolean customQuests : new boolean[] {false, true}) {
                NpcDrops d;
                try (ReferenceWorld ref = ReferenceWorld.boot("uranium.conf",
                        Map.of("want_openpk_points", String.valueOf(openpk), "want_custom_quests", String.valueOf(customQuests)))) {
                    d = ReferenceDrops.read(ref);
                }
                System.gc();
                b.append(NpcDropsFormat.write(openpk, customQuests, d));
                System.out.printf("want_openpk_points %s, want_custom_quests %s: %d NPC tables%n", openpk, customQuests, d.tables().size());
            }
        }
        Files.createDirectories(out.getParent());
        Files.writeString(out, b, StandardCharsets.UTF_8);
        System.out.println("written to " + out);
    }

    /** The commit the reference jar names in its {@code openrsc-reference.properties}. */
    private static String referenceGit(Path jar) throws IOException {
        try (JarFile in = new JarFile(jar.toFile())) {
            ZipEntry e = in.getEntry("openrsc-reference.properties");
            if (e == null) {
                throw new IllegalStateException(jar + " names no commit");
            }
            Properties p = new Properties();
            try (InputStream s = in.getInputStream(e)) {
                p.load(s);
            }
            return p.getProperty("git");
        }
    }
}
