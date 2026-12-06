package fastrsc.world.quests;

import fastrsc.world.config.ServerConfig;
import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

/**
 * The quests a world registers, in registration order: {@code World.getQuests()}. The quest list
 * packet sends them in this order ({@code ActionSender.java:1158-1178}), quest points are summed over
 * them ({@code Player.java:1401-1410}), and {@code World.getQuest} searches them ({@code World.java:352-359}).
 */
public record QuestList(List<Quest> quests) {

    /** Legends' Quest: a quest with a higher id is a custom one ({@code constants/Quests.java:53}). */
    static final int LEGENDS_QUEST = 49;

    /** Every quest plugin of the reference's {@code plugins.jar}, in load order. */
    static final List<Quest> PLUGINS = load("quest-plugins.tsv");

    public QuestList {
        quests = List.copyOf(quests);
    }

    /** What {@code World.registerQuest} keeps of the quest plugins on a world of {@code config}. */
    public static QuestList registered(ServerConfig config) {
        List<Quest> kept = new ArrayList<>();
        for (Quest quest : PLUGINS) {
            // The checks run before the custom-quest filter, and the id check sees only the quests kept
            // so far (World.java:701-715).
            if (quest.name().length() > 40) {
                throw new IllegalArgumentException("Quest name cannot be longer then 40 characters");
            }
            for (Quest k : kept) {
                if (k.id() == quest.id()) {
                    throw new IllegalArgumentException("Quest ID must be unique");
                }
            }
            if (!config.custom().wantCustomQuests() && quest.id() > LEGENDS_QUEST) {
                continue;
            }
            kept.add(quest);
        }
        return new QuestList(kept);
    }

    /** Every quest plugin, custom quests among them, in load order: the names a page shows a stored stage under. */
    public static List<Quest> plugins() {
        return PLUGINS;
    }

    /** {@code World.getQuest}: the first quest with {@code id} ({@code World.java:352-359}). */
    public Quest get(int id) {
        for (Quest quest : quests) {
            if (quest.id() == id) {
                return quest;
            }
        }
        throw new IllegalArgumentException("No quest found");
    }

    /** Reads a table of id, name, members, quest points and plugin class, tab-separated; {@code #} starts a comment line. */
    static List<Quest> load(String resource) {
        List<Quest> out = new ArrayList<>();
        try (InputStream in = QuestList.class.getResourceAsStream(resource)) {
            if (in == null) {
                throw new IllegalStateException("no resource " + resource);
            }
            BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8));
            for (String line; (line = r.readLine()) != null; ) {
                if (line.isEmpty() || line.startsWith("#")) {
                    continue;
                }
                String[] f = line.split("\t", -1);
                if (f.length != 5) {
                    throw new IllegalStateException(resource + ": not five fields: " + line);
                }
                if (!f[2].equals("true") && !f[2].equals("false")) {
                    throw new IllegalStateException(resource + ": members is neither true nor false: " + line);
                }
                out.add(new Quest(Integer.parseInt(f[0]), f[1], f[2].equals("true"), Integer.parseInt(f[3]), f[4]));
            }
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        return List.copyOf(out);
    }
}
