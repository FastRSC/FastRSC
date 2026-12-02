package fastrsc.content.api.content.clan;

import fastrsc.content.api.model.world.World;
import fastrsc.server.social.ClanState;

/** Upstream's {@code ClanManager} (com/openrsc/server/content/clan/ClanManager.java), as ported content reaches it: the engine's clans. */
public class ClanManager {

    private final World world;

    public ClanManager(World world) {
        this.world = world;
    }

    /** ClanManager.java:72-80: the first clan named or tagged so, ignoring case. */
    public Clan getClan(String exist) {
        ClanState.Clan c = world.handlers().clans().byNameOrTag(exist);
        return c == null ? null : new Clan(world, c);
    }
}
