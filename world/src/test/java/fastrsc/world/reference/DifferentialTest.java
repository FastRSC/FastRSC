package fastrsc.world.reference;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.drops.NpcDrops;
import fastrsc.world.drops.NpcDropsFormat;
import fastrsc.world.quests.Quest;
import fastrsc.world.quests.QuestList;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.TestInstance;

/**
 * One world config: the reference booted on it once, and fastrsc's config, image, quest list and NPC drop tables built
 * from the same files, each compared with the reference's. A subclass per config, so each boots in a JVM of its own.
 */
@Tag("differential")
@TestInstance(TestInstance.Lifecycle.PER_CLASS)
abstract class DifferentialTest {

    abstract String conf();

    private Path root;
    private ReferenceWorld ref;
    private ConfSettings settings;
    private ServerConfig config;

    @BeforeAll
    void boot() throws Exception {
        root = ReferenceWorld.dataRoot();
        ref = ReferenceWorld.boot(conf(), Map.of());
        settings = settings(ref, root, conf());
        config = ConfigParser.parse(settings, root, conf());
    }

    @AfterAll
    void close() throws Exception {
        if (ref != null) {
            ref.close();
        }
    }

    /** The image against the reference's loaded world, field by field. */
    @Test
    void imageMatchesReference() throws Exception {
        long t0 = System.nanoTime();
        WorldImage image = WorldImage.build(root, config);
        long cold = (System.nanoTime() - t0) / 1_000_000;
        t0 = System.nanoTime();
        WorldImage.build(root, config);
        long warm = (System.nanoTime() - t0) / 1_000_000;

        ImageDiff d = new ImageDiff(ref);
        d.all(settings, config, image, ImageDiff.upstreamConfigFields(ReferenceWorld.upstreamServer()));
        System.out.printf("%s: reference boot %d ms (%s); fastrsc image %d ms cold, %d ms warm; %d problems %s%n",
                conf(), ref.bootMillis(), referenceLoadTimes(ref), cold, warm, image.problems().size(),
                image.problems().subList(0, Math.min(5, image.problems().size())));
        System.out.print(d.diff().report());
        assertEquals(0, d.diff().count(), "differences: see the report above");
    }

    /**
     * The reference's {@code World.getQuests()} after its whole boot against {@link QuestList}, in order, each quest's id,
     * name, members flag, quest points and plugin class.
     */
    @Test
    void questListMatchesReference() throws Exception {
        List<Quest> theirs = ReferenceQuests.registered(ref);
        List<Quest> mine = QuestList.registered(config).quests();
        Diff d = new Diff();
        d.compare("quests", "quests", theirs, mine);
        System.out.printf("%s: want_custom_quests %s; reference %d quests, fastrsc %d; ids in order %s%n", conf(),
                config.custom().wantCustomQuests(), theirs.size(), mine.size(), mine.stream().map(Quest::id).toList());
        System.out.print(d.report());
        assertEquals(0, d.count(), "differences: see the report above");
    }

    /**
     * The reference's {@code World.npcDrops} after its whole boot against {@link NpcDrops#forConfig}, compared as their
     * written sections, so every table, entry, accessor, total weight, sharing, bone class and bad-luck modifier in order.
     */
    @Test
    void dropTablesMatchReference() throws Exception {
        boolean openpk = config.custom().wantOpenpkPoints();
        boolean customQuests = config.custom().wantCustomQuests();
        NpcDrops theirs = ReferenceDrops.read(ref);
        NpcDrops mine = NpcDrops.forConfig(config);
        String expected = NpcDropsFormat.write(openpk, customQuests, theirs);
        String actual = NpcDropsFormat.write(openpk, customQuests, mine);
        System.out.printf("%s: want_openpk_points %s, want_custom_quests %s; reference %d NPC tables, fastrsc %d%n", conf(), openpk,
                customQuests, theirs.tables().size(), mine.tables().size());
        assertEquals(expected, actual);
    }

    /**
     * The settings {@code ref} booted {@code conf} with: the files, then what EmbeddedServer.start lays
     * over them and the overrides {@link ReferenceWorld#boot} passes with none of its own.
     */
    static ConfSettings settings(ReferenceWorld ref, Path root, String conf) throws java.io.IOException {
        Map<String, String> overrides = Map.of(
                "server_port", "0",
                "io_threads", "1",
                "server_name", (String) ReferenceWorld.get(ref.config(), "SERVER_NAME"),
                "lockstep", "true",
                "db_type", "sqlite",
                "sqlite_in_memory", "true",
                "want_feature_websockets", "false");
        return ConfSettings.empty().read(root.resolve("connections.conf")).read(root.resolve(conf)).override(overrides);
    }

    private static final Pattern STAMP =Pattern.compile("^\\S+ (\\d\\d):(\\d\\d):(\\d\\d)\\.(\\d\\d\\d) .*?(Loading Game Definitions|Definitions Completed|Loading World\\.\\.\\.|World Completed|ms to load landscape)");

    /** The reference's own log of its definition and world loads, from the last boot in its log file. */
    private static String referenceLoadTimes(ReferenceWorld ref) throws java.io.IOException {
        long[] at = new long[4];
        String landscape = "";
        for (String line : Files.readAllLines(Path.of(ref.logFile()))) {
            Matcher m = STAMP.matcher(line);
            if (!m.find()) {
                continue;
            }
            long ms = ((Long.parseLong(m.group(1)) * 60 + Long.parseLong(m.group(2))) * 60 + Long.parseLong(m.group(3))) * 1000
                    + Long.parseLong(m.group(4));
            switch (m.group(5)) {
                case "Loading Game Definitions" -> at[0] = ms;
                case "Definitions Completed" -> at[1] = ms;
                case "Loading World..." -> at[2] = ms;
                case "World Completed" -> at[3] = ms;
                default -> landscape = line.substring(line.indexOf(" - ") + 3);
            }
        }
        return "definitions " + (at[1] - at[0]) + " ms, world " + (at[3] - at[2]) + " ms: " + landscape;
    }

    static final class Preservation extends DifferentialTest {
        @Override
        String conf() {
            return "preservation.conf";
        }
    }

    static final class Cabbage extends DifferentialTest {
        @Override
        String conf() {
            return "rsccabbage.conf";
        }
    }

    static final class Uranium extends DifferentialTest {
        @Override
        String conf() {
            return "uranium.conf";
        }
    }

    static final class Coleslaw extends DifferentialTest {
        @Override
        String conf() {
            return "rsccoleslaw.conf";
        }
    }

    static final class OpenPk extends DifferentialTest {
        @Override
        String conf() {
            return "openpk.conf";
        }
    }

    static final class Scape2001 extends DifferentialTest {
        @Override
        String conf() {
            return "2001scape.conf";
        }
    }
}
