package fastrsc.world.reference;

import static org.junit.jupiter.api.Assertions.assertEquals;

import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.quests.Quest;
import fastrsc.world.quests.QuestList;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Assumptions;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * One world config: the reference's {@code World.getQuests()} after its whole boot against fastrsc's
 * {@link QuestList} for the same files, in order, each quest's id, name, members flag, quest points and
 * plugin class. A subclass per config, so each boots in a JVM of its own.
 */
@Tag("differential")
abstract class QuestListDifferentialTest {

    abstract String conf();

    @Test
    void questListMatchesReference() throws Exception {
        Assumptions.assumeTrue(ReferenceWorld.jar() != null, "no world.referenceJar");
        Path root = ReferenceWorld.dataRoot();
        try (ReferenceWorld ref = ReferenceWorld.boot(conf(), Map.of())) {
            ServerConfig config = ConfigParser.parse(DifferentialTest.settings(ref, root, conf()), root, conf());
            List<Quest> theirs = ReferenceQuests.registered(ref);
            List<Quest> mine = QuestList.registered(config).quests();
            Diff d = new Diff();
            d.compare("quests", "quests", theirs, mine);
            System.out.printf("%s: want_custom_quests %s; reference %d quests, fastrsc %d; ids in order %s%n", conf(),
                    config.custom().wantCustomQuests(), theirs.size(), mine.size(), mine.stream().map(Quest::id).toList());
            System.out.print(d.report());
            assertEquals(0, d.count(), "differences: see the report above");
        }
    }

    static final class Preservation extends QuestListDifferentialTest {
        @Override
        String conf() {
            return "preservation.conf";
        }
    }

    static final class Cabbage extends QuestListDifferentialTest {
        @Override
        String conf() {
            return "rsccabbage.conf";
        }
    }

    static final class Uranium extends QuestListDifferentialTest {
        @Override
        String conf() {
            return "uranium.conf";
        }
    }

    static final class Coleslaw extends QuestListDifferentialTest {
        @Override
        String conf() {
            return "rsccoleslaw.conf";
        }
    }

    static final class OpenPk extends QuestListDifferentialTest {
        @Override
        String conf() {
            return "openpk.conf";
        }
    }

    static final class Scape2001 extends QuestListDifferentialTest {
        @Override
        String conf() {
            return "2001scape.conf";
        }
    }
}
