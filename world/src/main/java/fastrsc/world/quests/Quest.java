package fastrsc.world.quests;

/**
 * One quest plugin: the four values its {@code QuestInterface} answers ({@code QuestInterface.java:11-32}).
 *
 * @param questPoints what completing it is worth: {@code QuestRewardRegistrar}'s table, the same on every
 *     config ({@code QuestRewardRegistrar.java:36-426})
 * @param plugin the plugin class upstream registers it from, whose place in {@code plugins.jar} decides
 *     its place in the list
 */
public record Quest(int id, String name, boolean members, int questPoints, String plugin) {}
