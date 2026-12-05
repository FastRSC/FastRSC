package fastrsc.server.social;

/**
 * One change to the clans, as data, so it can cross to every world: what upstream's {@code Clan} and
 * {@code ClanManager} methods change (content/clan/Clan.java, ClanManager.java), and a line of clan chat, which changes
 * nothing but goes the same way so it keeps its order among them.
 */
public sealed interface ClanOp {

    /** The clan the op is about; for a {@link Create}, the id the maker's world gave it. */
    int clan();

    /** {@code InterfaceOptionHandler}'s create (InterfaceOptionHandler.java:388-400): a clan led by its maker. */
    record Create(int clan, String name, String tag, String leader) implements ClanOp {}

    /**
     * {@code Clan.addPlayer} once the clan has a leader (Clan.java:27-51), with the joiner's group and the icon it chose
     * ({@code ::set_icon}, -1 for none), from which the line it sends every member takes its icon ({@code getIcon},
     * Clan.java:155).
     */
    record Join(int clan, String username, int group, int preferredIcon) implements ClanOp {}

    /** {@code Clan.removePlayer(username)} (Clan.java:53-80): a leave or a kick, the name as the caller gave it. */
    record Leave(int clan, String username) implements ClanOp {}

    /** {@code Clan.updateRankPlayer(actor, username, rank)} past its tests (Clan.java:82-116). */
    record Rank(int clan, String actor, String username, int rank) implements ClanOp {}

    /** {@code CLAN_SETTINGS} past its tests (InterfaceOptionHandler.java:477-509): a setting past 2 changes none. */
    record Settings(int clan, String actor, int setting, int state) implements ClanOp {}

    /**
     * {@code Clan.messageChat(player, string)} (Clan.java:151-158): the sender's name, group and chosen icon (-1 for
     * none), which its icon is taken from, and the line.
     */
    record Chat(int clan, String from, int fromGroup, int fromPreferredIcon, String text) implements ClanOp {}
}
