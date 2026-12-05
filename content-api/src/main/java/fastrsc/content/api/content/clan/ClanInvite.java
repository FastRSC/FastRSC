package fastrsc.content.api.content.clan;

import fastrsc.content.api.model.entity.player.Player;

/**
 * Upstream's {@code ClanInvite} (com/openrsc/server/content/clan/ClanInvite.java), as ported content reaches it: the
 * invitation the engine's {@code Clans} holds for {@code invited}.
 */
public class ClanInvite {

    private final Player invited;

    public ClanInvite(Player invited) {
        this.invited = invited;
    }

    /** ClanInvite.java:18-70. */
    public static void createClanInvite(Player player, Player invited) {
        player.getWorld().handlers().clans().createInvite(player.engine(), invited.engine());
    }

    /** ClanInvite.java:71-84. */
    public static void createClanJoinRequest(Clan c, Player requestor) {
        requestor.getWorld().handlers().clans().joinRequest(c.engine(), requestor.engine());
    }

    /** ClanInvite.java:99-108. */
    public void accept() {
        invited.getWorld().handlers().clans().accept(invited.engine());
    }
}
