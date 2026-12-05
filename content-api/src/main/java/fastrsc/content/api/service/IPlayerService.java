package fastrsc.content.api.service;

import fastrsc.content.api.database.GameDatabaseException;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import java.util.List;

/** Upstream's {@code IPlayerService} (com/openrsc/server/service/IPlayerService.java), as ported content reaches it: a stub throws until it is built. */
public interface IPlayerService {

    void savePlayerCache(Player player) throws GameDatabaseException;

    List<Item> retrievePlayerInventory(String username) throws GameDatabaseException;

    List<Item> retrievePlayerBank(String username) throws GameDatabaseException;
}
