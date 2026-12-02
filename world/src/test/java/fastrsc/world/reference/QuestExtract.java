package fastrsc.world.reference;

import fastrsc.harness.replay.DataRoots;
import fastrsc.world.quests.Quest;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.jar.JarFile;
import java.util.zip.ZipEntry;

/**
 * Writes fastrsc's quest-plugin table from the reference: {@code ./gradlew :world:extractQuests
 * -Pworld.referenceJar=<jar>}. The reference boots Uranium with {@code want_custom_quests} on, so
 * {@code World.registerQuest} drops none (World.java:713-715), and its {@code World.getQuests()} is
 * written in order. The run fails unless that list is every quest plugin, in the order the plugin loop
 * met them.
 */
public final class QuestExtract {

    private QuestExtract() {}

    public static void main(String[] args) throws Exception {
        Path out = Path.of(args[0]);
        Path jar = ReferenceWorld.jar();
        if (jar == null) {
            throw new IllegalArgumentException("no world.referenceJar");
        }
        List<Quest> quests;
        List<String> plugins;
        try (ReferenceWorld ref = ReferenceWorld.boot("uranium.conf", Map.of("want_custom_quests", "true"))) {
            quests = ReferenceQuests.registered(ref);
            plugins = ReferenceQuests.questPlugins(ref);
        }
        List<String> registered = quests.stream().map(Quest::plugin).toList();
        if (!registered.equals(plugins)) {
            throw new IllegalStateException("registered " + registered + " but the plugin loop met " + plugins);
        }
        StringBuilder b = new StringBuilder();
        b.append("# Every quest plugin of the reference's plugins.jar, in the order PluginHandler.initPlugins\n");
        b.append("# registers them: the jar's entry order (PluginHandler.java:70-82, PluginJarLoader.java:39-46).\n");
        b.append("# fastrsc.world.quests.QuestList applies World.registerQuest's filter (World.java:701-718).\n");
        b.append("#\n");
        b.append("# Reference: git ").append(referenceGit(jar)).append(", jar sha256 ").append(DataRoots.sha256(jar)).append(".\n");
        b.append("# Extracted by fastrsc.world.reference.QuestExtract (./gradlew :world:extractQuests\n");
        b.append("# -Pworld.referenceJar=<jar>): the reference booted on uranium.conf with want_custom_quests on,\n");
        b.append("# its World.getQuests() read by reflection, and checked to be every QuestInterface class the\n");
        b.append("# plugin loop met, in its order.\n");
        b.append("#\n");
        b.append("# id\tname\tmembers\tquest points\tplugin class\n");
        for (Quest q : quests) {
            if (q.name().contains("\t") || q.name().contains("\n")) {
                throw new IllegalStateException("a quest name with a tab or a line break: " + q);
            }
            b.append(q.id()).append('\t').append(q.name()).append('\t').append(q.members()).append('\t')
                    .append(q.questPoints()).append('\t').append(q.plugin()).append('\n');
        }
        Files.createDirectories(out.getParent());
        Files.writeString(out, b, StandardCharsets.UTF_8);
        System.out.println(quests.size() + " quests written to " + out);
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
