package fastrsc.content.api.content.clan;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;
import fastrsc.server.social.ClanState;

/**
 * Upstream's {@code Clan} (com/openrsc/server/content/clan/Clan.java), as ported content reaches it: a view over the
 * engine's clan, whose changes go through the engine's {@code Clans}, which sends what upstream's methods send and
 * hands each change to the world's clan book (design §8).
 */
public class Clan {

    private final World world;
    private final ClanState.Clan clan;

    public Clan(World world, ClanState.Clan clan) {
        this.world = world;
        this.clan = clan;
    }

    /** The engine's clan this views. */
    public ClanState.Clan engine() {
        return clan;
    }

    /** Clan.java:53-80: a leave, or a kick by the name as given. */
    public void removePlayer(String username) {
        world.handlers().clans().removePlayer(clan, username);
    }

    /** Clan.java:151-158, for {@code player}'s own clan: to its members here and on every other clan world. */
    public void messageChat(Player player, String string) {
        world.handlers().clans().messageChat(player.engine(), string);
    }

    public String getClanName() {
        return clan.name;
    }

    public String getClanTag() {
        return clan.tag;
    }

    public ClanPlayer getLeader() {
        return clan.leader == null ? null : new ClanPlayer(clan.leader);
    }

    /** Clan.java:217-228: false for a player in no clan; a setting past 2 throws, as {@code clanSetting[3]} does. */
    public boolean isAllowed(int setting, Player player) {
        return world.handlers().clans().allowed(clan, setting, player.engine());
    }

    public int getAllowSearchJoin() {
        return clan.settings[2];
    }
}
