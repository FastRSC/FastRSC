package fastrsc.content.api.database;

import fastrsc.content.api.database.struct.LinkedPlayer;
import fastrsc.content.api.database.struct.PlayerData;
import fastrsc.content.api.database.struct.PlayerFriend;
import fastrsc.content.api.database.struct.PlayerIps;
import fastrsc.content.api.database.struct.PlayerLoginData;
import fastrsc.content.api.external.ItemLoc;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import java.util.List;
import java.util.Map;

/**
 * Upstream's {@code GameDatabase} (com/openrsc/server/database/GameDatabase.java), as ported content reaches it: the
 * world's ({@code Server.getDatabase}), a {@link WorldDatabase}.
 */
public abstract class GameDatabase {

    protected GameDatabase() {}

    public abstract void queryCopyPassword(String username, String hash, String salt) throws GameDatabaseException;

    public abstract PlayerData queryLoadPlayerData(Player player) throws GameDatabaseException;

    public abstract PlayerData queryLoadPlayerData(String username) throws GameDatabaseException;

    public abstract long queryCheckPlayerMute(int playerId, int muteType) throws GameDatabaseException;

    public abstract Map<String, Long> queryCheckPlayerMutesByUsernames(List<String> usernames, int muteType) throws GameDatabaseException;

    public abstract void queryBatchInsertPlayerMutes(List<String> usernames, long muteExpireTimestamp, int muteType) throws GameDatabaseException;

    public abstract PlayerFriend getProperUsernameCapitalization(String username) throws GameDatabaseException;

    public abstract boolean playerExists(String username) throws GameDatabaseException;

    public abstract int playerIdFromUsername(String username) throws GameDatabaseException;

    public abstract PlayerIps playerIps(String username) throws GameDatabaseException;

    public abstract LinkedPlayer[] linkedPlayers(String loginIp, String creationIp) throws GameDatabaseException;

    /**
     * GameDatabase.java:452-454: a {@code grounditems} row, which nothing reads back (the boot loads its ground items from
     * the world's files, WorldPopulator.java:146-173, the database's load commented out at :150), so it is dropped.
     */
    public void addItemSpawn(ItemLoc loc) throws GameDatabaseException {}

    /**
     * GameDatabase.java:456-458: the {@code grounditems} row deleted, which nothing reads, so dropped as
     * {@link #addItemSpawn}'s. Asked of a ground item that is no spawn, the statement's {@code loc.getId()} throws
     * (MySqlGameDatabase.java:2505-2509).
     */
    public void removeItemSpawn(ItemLoc loc) throws GameDatabaseException {
        java.util.Objects.requireNonNull(loc);
    }

    /**
     * GameDatabase.java:464-482: the ban, and its reply line, which upstream returns; here {@code reply} has it once the
     * ban's reach is read off the game thread, a deliberate deviation (design §2, D-sanction-reach).
     */
    public abstract void banPlayer(String userNameToBan, Player bannedBy, long bannedForMinutes, java.util.function.Consumer<String> reply);

    public abstract void banPlayersByUsernames(List<String> usernames, Player bannedBy, int minutes) throws GameDatabaseException;

    public abstract String unmutePlayersByLoginIp(String ip);

    public abstract PlayerLoginData getPlayerLoginData(String username) throws GameDatabaseException;

    public abstract void itemPurge(Item item) throws GameDatabaseException;

    public abstract void inventoryRemove(int playerDatabaseId, Item item) throws GameDatabaseException;

    public abstract void bankRemove(int playerDatabaseId, Item item) throws GameDatabaseException;

    public abstract void bankRemovePartialStack(int playerDatabaseId, Item item, int amountToRemove) throws GameDatabaseException;

    public abstract long checkPlayerMute(int playerId, int muteType);

    public abstract void insertPlayerMute(int playerId, long duration, int muteType) throws GameDatabaseException;

    public abstract void updatePlayerMute(int playerId, long duration, int muteType) throws GameDatabaseException;

    public abstract void batchUpdatePlayerMutes(List<String> usernames, long muteExpireTimestamp, int muteType);

    public abstract void updatePlayerLocation(int playerId, Point newLocation) throws GameDatabaseException;
}
