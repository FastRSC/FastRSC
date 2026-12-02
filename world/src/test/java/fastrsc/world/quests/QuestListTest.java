package fastrsc.world.quests;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertThrows;

import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.nio.file.Path;
import java.util.Comparator;
import java.util.List;
import java.util.Map;
import java.util.stream.IntStream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

class QuestListTest {

    @TempDir
    Path dir;

    private ServerConfig config(boolean customQuests) {
        return ConfigParser.parse(new ConfSettings(Map.of("want_custom_quests", String.valueOf(customQuests))), dir, "test.conf");
    }

    @Test
    void everyQuestIdOnce() {
        assertEquals(IntStream.rangeClosed(0, 51).boxed().toList(), QuestList.PLUGINS.stream().map(Quest::id).sorted().toList());
    }

    @Test
    void theTableIsInPluginJarOrder() {
        List<String> paths = QuestList.PLUGINS.stream().map(q -> q.plugin().replace('.', '/') + ".class").toList();
        assertEquals(paths.stream().sorted(Comparator.naturalOrder()).toList(), paths);
        assertEquals("Dragon slayer", QuestList.PLUGINS.get(4).name(), "class DragonSlayer sorts after Dorics, id 16 after 3");
    }

    @Test
    void customQuestsNeedWantCustomQuests() {
        assertEquals(QuestList.PLUGINS, QuestList.registered(config(true)).quests());
        List<Quest> authentic = QuestList.registered(config(false)).quests();
        assertEquals(QuestList.PLUGINS.stream().filter(q -> q.id() <= QuestList.LEGENDS_QUEST).toList(), authentic);
        assertEquals(50, authentic.size());
        assertEquals(List.of(51, 50), QuestList.registered(config(true)).quests().subList(50, 52).stream().map(Quest::id).toList(),
                "Peeling the Onion's class sorts first");
    }

    @Test
    void getIsByIdAndThrowsForAQuestNotRegistered() {
        assertEquals("Dragon slayer", QuestList.registered(config(false)).get(16).name());
        assertEquals("Rune mysteries (members)", QuestList.registered(config(true)).get(50).name());
        IllegalArgumentException e = assertThrows(IllegalArgumentException.class, () -> QuestList.registered(config(false)).get(50));
        assertEquals("No quest found", e.getMessage());
    }
}
