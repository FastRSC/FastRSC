package fastrsc.world.reference;

import static fastrsc.world.reference.ReferenceWorld.call;
import static fastrsc.world.reference.ReferenceWorld.get;

import fastrsc.world.quests.Quest;
import java.util.ArrayList;
import java.util.List;

/** The reference's quests, read by reflection. */
final class ReferenceQuests {

    private ReferenceQuests() {}

    /** {@code World.getQuests()}, in its order, each as its four {@code QuestInterface} values and its class. */
    static List<Quest> registered(ReferenceWorld ref) {
        List<Quest> out = new ArrayList<>();
        for (Object q : (List<?>) call(ref.world(), "getQuests")) {
            out.add(new Quest((Integer) call(q, "getQuestId"), (String) call(q, "getQuestName"),
                    (Boolean) call(q, "isMembers"), (Integer) call(q, "getQuestPoints"), q.getClass().getName()));
        }
        return out;
    }

    /**
     * The plugin classes {@code PluginHandler.initPlugins} hands to {@code World.registerQuest}: those of
     * its loader's classes that implement {@code QuestInterface}, in the loop's order
     * ({@code PluginHandler.java:70-82}).
     */
    static List<String> questPlugins(ReferenceWorld ref) throws ClassNotFoundException {
        Object handler = call(ref.server(), "getPluginHandler");
        Class<?> questInterface = Class.forName("com.openrsc.server.plugins.QuestInterface", false,
                ref.server().getClass().getClassLoader());
        List<String> out = new ArrayList<>();
        for (Object c : (List<?>) call(get(handler, "loader"), "getLoadedClasses")) {
            if (questInterface.isAssignableFrom((Class<?>) c)) {
                out.add(((Class<?>) c).getName());
            }
        }
        return out;
    }
}
