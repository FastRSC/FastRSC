package fastrsc.content.api.service;

import fastrsc.content.api.database.GameDatabaseException;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import java.util.List;

/**
 * Upstream's {@code PlayerService} (service/PlayerService.java) as content reaches it. Its database is the world's store,
 * which the engine writes in its saves.
 */
public final class PlayerService implements IPlayerService {

    /**
     * PlayerService.java:430-441: the OpenPK points and the spell timer into the cache, then the cache written, and
     * nothing else: no quest points recounted, as a whole save's are. The desert heat's counter is read from an attribute
     * "Desert Heat" that nothing sets (the event only bears that name, DesertHeatEvent.java:21), so it is never stored.
     */
    @Override
    public void savePlayerCache(Player player) throws GameDatabaseException {
        if (player.getConfig().WANT_OPENPK_POINTS) {
            player.getCache().store("openpk_points", player.getOpenPkPoints());
        }
        player.getCache().store("last_spell_cast", player.getCastTimer());
        player.getWorld().engine().saveCache.accept(player.engine());
    }

    private final fastrsc.content.api.model.world.World world;

    public PlayerService(fastrsc.content.api.model.world.World world) {
        this.world = world;
    }

    /** PlayerService.java:232-243: the saved inventory in slot order, or "Could not find player." for no character here. */
    @Override
    public List<Item> retrievePlayerInventory(String username) throws GameDatabaseException {
        return database().retrieve(world, username, 0);
    }

    /** PlayerService.java:299-310: the saved bank in slot order, or "Could not find player." for no character here. */
    @Override
    public List<Item> retrievePlayerBank(String username) throws GameDatabaseException {
        return database().retrieve(world, username, 2);
    }

    private fastrsc.content.api.database.WorldDatabase database() {
        return (fastrsc.content.api.database.WorldDatabase) world.getServer().getDatabase();
    }
}
