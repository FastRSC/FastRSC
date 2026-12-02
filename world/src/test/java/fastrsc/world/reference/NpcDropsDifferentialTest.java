package fastrsc.world.reference;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.drops.NpcDrops;
import fastrsc.world.drops.NpcDropsFormat;
import java.nio.file.Path;
import java.util.Map;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * One world config: the reference's {@code World.npcDrops} after its whole boot against
 * {@link NpcDrops#forConfig} for the same files, compared as their written sections, so every table,
 * entry, accessor, total weight, sharing, bone class and bad-luck modifier in order. A subclass per
 * config, so each boots in a JVM of its own.
 */
@Tag("differential")
abstract class NpcDropsDifferentialTest {

    abstract String conf();

    @Test
    void dropTablesMatchReference() throws Exception {
        Assumptions.assumeTrue(ReferenceWorld.jar() != null, "no world.referenceJar");
        Path root = ReferenceWorld.dataRoot();
        try (ReferenceWorld ref = ReferenceWorld.boot(conf(), Map.of())) {
            ServerConfig config = ConfigParser.parse(DifferentialTest.settings(ref, root, conf()), root, conf());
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
    }

    static final class Preservation extends NpcDropsDifferentialTest {
        @Override
        String conf() {
            return "preservation.conf";
        }
    }

    static final class Cabbage extends NpcDropsDifferentialTest {
        @Override
        String conf() {
            return "rsccabbage.conf";
        }
    }

    static final class Uranium extends NpcDropsDifferentialTest {
        @Override
        String conf() {
            return "uranium.conf";
        }
    }

    static final class Coleslaw extends NpcDropsDifferentialTest {
        @Override
        String conf() {
            return "rsccoleslaw.conf";
        }
    }

    static final class OpenPk extends NpcDropsDifferentialTest {
        @Override
        String conf() {
            return "openpk.conf";
        }
    }

    static final class Scape2001 extends NpcDropsDifferentialTest {
        @Override
        String conf() {
            return "2001scape.conf";
        }
    }
}
