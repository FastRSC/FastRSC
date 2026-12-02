package fastrsc.content.api.database;

import fastrsc.content.api.Server;
import fastrsc.content.api.database.impl.mysql.queries.logging.StaffLog;
import fastrsc.content.api.database.struct.LinkedPlayer;
import fastrsc.content.api.database.struct.PlayerData;
import fastrsc.content.api.database.struct.PlayerFriend;
import fastrsc.content.api.database.struct.PlayerIps;
import fastrsc.content.api.database.struct.PlayerLoginData;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.UnregisterForcefulness;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.util.rsc.DataConversions;
import fastrsc.server.CheckResult;
import fastrsc.server.SqlLane;
import fastrsc.server.net.ClientAddresses;
import fastrsc.server.model.GameWorld;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.persist.StaffIndex;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;

/**
 * The world's {@code GameDatabase}: upstream's queries (MySqlGameDatabase.java, MySqlQueries.java) answered on the game
 * thread from the world's {@link StaffIndex} as the reference's SQLite answers them, and written to the store on its lanes
 * ({@link SqlLane#write}), so no lookup waits for the store. A statement SQLite cannot run (an {@code UPDATE} or
 * {@code DELETE} with a {@code JOIN}) runs as MySQL runs it, as upstream's live worlds do. The SQL pool's work reads the
 * store, as upstream's SQL thread reads its database. Times are the wall clock's, as every time stored is.
 */
public final class WorldDatabase extends GameDatabase {

    private final Server server;

    /** Where an item {@code retrievePlayerInventory} or {@code retrievePlayerBank} handed out is stored, and as what. */
    private record Stored(long characterId, String username, int container, CharacterRow.Slot loaded) {}

    private final Map<fastrsc.server.model.player.Item, Stored> stored = new java.util.WeakHashMap<>();

    public WorldDatabase(Server server) {
        this.server = server;
    }

    private GameWorld world() {
        return server.engineWorld();
    }

    private StaffIndex index() {
        return world().staffIndex;
    }

    private SqlLane sql() {
        return world().sql;
    }

    private static GameDatabaseException failure(SqlLane.StoreFailure e) {
        return new GameDatabaseException(GameDatabase.class, String.valueOf(e.getCause().getMessage()));
    }

    /** SQLUtils.java:4-6: {@code _} and {@code %} behind a backslash, which SQLite's {@code LIKE} reads as a character. */
    private static String escapeLike(String parameter) {
        return parameter.replace("_", "\\_").replace("%", "\\%");
    }

    /**
     * A cache value read with {@code getLong}: one that is no number fails as fixes5's {@code queryCheckPlayerMute} does
     * (MySqlGameDatabase.java:2663-2683).
     */
    private static long cacheLong(String value) {
        try {
            return Long.parseLong(value.trim());
        } catch (NumberFormatException e) {
            throw new GameDatabaseException(GameDatabase.class, "Cannot determine value type from string '" + value + "'");
        }
    }

    /** The mute key of {@code muteType} (MySqlGameDatabase.java:2667-2671). */
    private static String muteKey(int muteType) {
        return muteType == 0 ? "mute_expires" : "global_mute";
    }

    /** GameDatabase.java:1108-1127: a duration in minutes as the time it ends, -1 and 0 as given. */
    private long muteEnd(long duration) {
        return duration != -1 && duration != 0 ? world().wallTime() + (duration * 60000L) : duration;
    }

    /** MySqlGameDatabase.java:381-392: {@code copyPassword}, {@code username = ?} as given. */
    @Override
    public void queryCopyPassword(String username, String hash, String salt) {
        sql().write(sql().store().copyPassword(hash, username), "a copied password");
    }

    /**
     * MySqlGameDatabase.java:394-417: {@code username like ?}, the first by id; null for none. The account's password
     * stays in the store: {@code password} names the account whose password {@link #queryCopyPassword} copies.
     */
    @Override
    public PlayerLoginData getPlayerLoginData(String username) {
        StaffIndex.Entry e = index().like(username);
        if (e == null) {
            return null;
        }
        PlayerLoginData d = new PlayerLoginData();
        d.password = e.username;
        return d;
    }

    /**
     * MySqlGameDatabase.java:543-600: the player's saved row. Only what no save of this session changes is read here,
     * from the world's player: its id, name, former name and creation date.
     */
    @Override
    public PlayerData queryLoadPlayerData(Player player) {
        PlayerData d = new PlayerData();
        d.playerId = player.getDatabaseID();
        d.username = player.getUsername();
        d.former_name = player.engine().formerName;
        d.creationDate = player.engine().createdAt;
        return d;
    }

    /**
     * MySqlGameDatabase.java:605-660, player.xml:3-8 ({@code username like}, quotes doubled by NamedParameterQuery.java:85):
     * the first by id; null for none. No creation date is read there. The former name is the account's, from the
     * deployment's account index.
     */
    @Override
    public PlayerData queryLoadPlayerData(String username) {
        StaffIndex.Entry e = index().like(username);
        if (e == null) {
            return null;
        }
        PlayerData d = new PlayerData();
        d.playerId = (int) e.id;
        d.groupId = e.groupId;
        d.username = e.username;
        d.totalLevel = e.totalLevel;
        d.loginDate = e.loginDate;
        d.former_name = formerName(e.username);
        return d;
    }

    /**
     * MySqlGameDatabase.java:2663-2683: the character's saved {@code mute_expires} (type 0) or {@code global_mute},
     * {@code Integer.MIN_VALUE} without one.
     */
    @Override
    public long queryCheckPlayerMute(int playerId, int muteType) {
        StaffIndex.Entry e = index().byId(playerId);
        StaffIndex.CacheValue v = e == null ? null : e.mute(muteType);
        return v == null ? Integer.MIN_VALUE : cacheLong(v.value());
    }

    /** GameDatabase.java:1104-1106. */
    @Override
    public long checkPlayerMute(int playerId, int muteType) {
        return queryCheckPlayerMute(playerId, muteType);
    }

    /** GameDatabase.java:1108-1113, MySqlGameDatabase.java:2686-2704: the key added as a Long. */
    @Override
    public void insertPlayerMute(int playerId, long duration, int muteType) {
        insertMutes(ids(index().byId(playerId)), muteEnd(duration), muteType);
    }

    /** GameDatabase.java:1122-1127, MySqlGameDatabase.java:2706-2722: an existing key's value, its type kept. */
    @Override
    public void updatePlayerMute(int playerId, long duration, int muteType) {
        updateMutes(ids(index().byId(playerId)), muteEnd(duration), muteType);
    }

    /**
     * MySqlGameDatabase.java:2724-2760: {@code pc.type = 3 AND LOWER(p.username) IN (…)}, by the name lowered; a name
     * matching none is left out.
     */
    @Override
    public Map<String, Long> queryCheckPlayerMutesByUsernames(List<String> usernames, int muteType) {
        Map<String, Long> out = new HashMap<>();
        if (usernames == null || usernames.isEmpty()) {
            return out;
        }
        for (StaffIndex.Entry e : named(usernames)) {
            StaffIndex.CacheValue v = e.mute(muteType);
            if (v != null && v.type() == 3) {
                out.put(e.username.toLowerCase(), cacheLong(v.value()));
            }
        }
        return out;
    }

    /** MySqlGameDatabase.java:2762-2790: {@code INSERT … SELECT} for each character {@code LOWER(username) IN (…)}. */
    @Override
    public void queryBatchInsertPlayerMutes(List<String> usernames, long muteExpireTimestamp, int muteType) {
        if (usernames == null || usernames.isEmpty()) {
            return;
        }
        insertMutes(named(usernames), muteExpireTimestamp, muteType);
    }

    /** MySqlGameDatabase.java:2792-2822, an {@code UPDATE … JOIN}: each existing key's value, its type kept. */
    @Override
    public void batchUpdatePlayerMutes(List<String> usernames, long muteExpireTimestamp, int muteType) {
        if (usernames == null || usernames.isEmpty()) {
            return;
        }
        updateMutes(named(usernames), muteExpireTimestamp, muteType);
    }

    /** The characters {@code LOWER(username) IN (…)} names, by id, the names lowered as Java lowers them. */
    private List<StaffIndex.Entry> named(List<String> usernames) {
        java.util.Set<String> wanted = new java.util.HashSet<>();
        for (String u : usernames) {
            wanted.add(StaffIndex.fold(u.toLowerCase()));
        }
        List<StaffIndex.Entry> out = new ArrayList<>();
        for (StaffIndex.Entry e : index().scan()) {
            if (wanted.contains(StaffIndex.fold(e.username))) {
                out.add(e);
            }
        }
        return out;
    }

    private static List<StaffIndex.Entry> ids(StaffIndex.Entry e) {
        return e == null ? List.of() : List.of(e);
    }

    private void insertMutes(List<StaffIndex.Entry> entries, long value, int muteType) {
        if (entries.isEmpty()) {
            return;
        }
        String text = String.valueOf(value);
        List<Long> ids = new ArrayList<>();
        for (StaffIndex.Entry e : entries) {
            e.mute(muteType, new StaffIndex.CacheValue(3, text));
            ids.add(e.id);
        }
        sql().write(sql().store().insertCache(entries.getFirst().username, ids, muteKey(muteType), 3,
                String.valueOf(value)), "a mute");
    }


    private void updateMutes(List<StaffIndex.Entry> entries, long value, int muteType) {
        String text = String.valueOf(value);
        List<Long> ids = new ArrayList<>();
        for (StaffIndex.Entry e : entries) {
            StaffIndex.CacheValue had = e.mute(muteType);
            if (had != null) {
                e.mute(muteType, new StaffIndex.CacheValue(had.type(), text));
                ids.add(e.id);
            }
        }
        if (!ids.isEmpty()) {
            sql().write(sql().store().updateCache(entries.getFirst().username, ids, muteKey(muteType),
                    String.valueOf(value)), "a mute");
        }
    }

    /**
     * GameDatabase.java:464-482 and MySqlGameDatabase.java:225-251: the player kicked if online, the staff row, then
     * every character the name matches {@code LIKE}: escaped for a ban for good, as given otherwise, so a wildcard bans
     * or lifts every name it matches. The reply names the account whether or not one matched, as an update of no row
     * does. The ban's {@code offences + 1} has no column here.
     *
     * <p>Two more deliberate deviations (design §2, U43, U112). An unban leaves an online player playing, as
     * {@link #banPlayersByUsernames} does; upstream kicks it as banned before it tests the time (:467-469, :471).
     * And the staff row names the banned player, where upstream names the staff member twice (:472, :474).
     */
    @Override
    public void banPlayer(String userNameToBan, Player bannedBy, long bannedForMinutes, java.util.function.Consumer<String> reply) {
        // Upstream tests the rank of a target online on its world alone, on its group in play, before this call
        // (Moderator.java:1240-1245); a target not online here is tested on its stored group, before anything is written,
        // a deliberate deviation (design §2, U165).
        if (bannedBy.getWorld().getPlayer(DataConversions.usernameToHash(userNameToBan)) == null
                && fastrsc.content.api.util.StaffRank.protects(bannedBy, userNameToBan)) {
            reply.accept("You can not ban a staff member of equal or greater rank.");
            return;
        }
        // A ban the staff member could not give is neither lifted nor shortened by them, for any name the pattern
        // matches, each read as the store holds it off the game thread, the ban made once it is read, a deliberate deviation (design §2, D-sanction-reach).
        long asked = bannedForMinutes == -1 || bannedForMinutes == 0 ? bannedForMinutes : world().wallTime() + (bannedForMinutes * 60000);
        List<StaffIndex.Entry> matched = index().allLike(bannedForMinutes == -1 ? escapeLike(userNameToBan) : userNameToBan);
        fastrsc.content.api.util.StaffRank.bansOutOfReach(bannedBy, matched.stream().map(e -> e.username).toList(), asked, reply, held -> {
            for (StaffIndex.Entry e : matched) {
                if (held.contains(e.username.toLowerCase(java.util.Locale.ROOT))) {
                    reply.accept(fastrsc.server.staff.SanctionReach.line(e.username, fastrsc.server.staff.SanctionReach.Kind.BAN));
                    return;
                }
            }
            reply.accept(banInReach(userNameToBan, bannedBy, bannedForMinutes));
        });
    }

    /** {@link #banPlayer}'s ban once its reach is read: the kick, the staff row and the ban; its reply line. */
    private String banInReach(String userNameToBan, Player bannedBy, long bannedForMinutes) {
        Player player = bannedBy.getWorld().getPlayer(DataConversions.usernameToHash(userNameToBan));
        if (player != null && bannedForMinutes != 0) {
            player.unregister(UnregisterForcefulness.FORCED, "You have been banned by " + bannedBy.getUsername() + " "
                    + (bannedForMinutes == -1 ? "permanently" : " for " + bannedForMinutes + " minutes"));
        }
        if (bannedForMinutes == 0) {
            server.getGameLogger().addQuery(new StaffLog(bannedBy, 11, player, userNameToBan + " was unbanned by "
                    + bannedBy.getUsername()));
        } else {
            server.getGameLogger().addQuery(new StaffLog(bannedBy, 11, player, userNameToBan + " was banned by "
                    + bannedBy.getUsername() + " " + (bannedForMinutes == -1 ? "permanently" : " for " + bannedForMinutes + " minutes")));
        }
        String replyMessage;
        long until;
        String pattern;
        if (bannedForMinutes == -1) {
            until = -1;
            pattern = escapeLike(userNameToBan);
            replyMessage = userNameToBan + " has been banned permanently";
        } else if (bannedForMinutes == 0) {
            until = 0;
            pattern = userNameToBan;
            replyMessage = userNameToBan + " has been unbanned.";
        } else {
            until = world().wallTime() + (bannedForMinutes * 60000);
            pattern = userNameToBan;
            replyMessage = userNameToBan + " has been banned for " + bannedForMinutes + " minutes";
        }
        ban(index().allLike(pattern), until, player == null && bannedForMinutes != 0 ? List.of(userNameToBan) : List.of());
        return replyMessage;
    }

    /**
     * {@link #banPlayer} for a player online on another world (docs/account-changes.md §4.9): the account's ban made in
     * the store, which tests its rank on its stored group (Moderator.java:1240-1245, U165) and, unless it is a lift, kicks
     * its player where its session is held; then the staff row and {@code reply} with {@code banPlayer}'s line.
     */
    public void banElsewhere(String userNameToBan, Player bannedBy, long bannedForMinutes, java.util.function.Consumer<String> reply) {
        long until = bannedForMinutes == -1 || bannedForMinutes == 0 ? bannedForMinutes : world().wallTime() + (bannedForMinutes * 60000);
        // As banPlayer's, a deliberate deviation (design §2, D-sanction-reach).
        fastrsc.content.api.util.StaffRank.bansOutOfReach(bannedBy, List.of(userNameToBan), until, reply, held -> {
            if (!held.isEmpty()) {
                reply.accept(fastrsc.server.staff.SanctionReach.line(userNameToBan, fastrsc.server.staff.SanctionReach.Kind.BAN));
                return;
            }
            banElsewhereInReach(userNameToBan, bannedBy, bannedForMinutes, until, reply);
        });
    }

    private void banElsewhereInReach(String userNameToBan, Player bannedBy, long bannedForMinutes, long until, java.util.function.Consumer<String> reply) {
        String replyMessage = bannedForMinutes == -1 ? userNameToBan + " has been banned permanently"
                : bannedForMinutes == 0 ? userNameToBan + " has been unbanned."
                : userNameToBan + " has been banned for " + bannedForMinutes + " minutes";
        fastrsc.content.api.util.Elsewhere.change(bannedBy, fastrsc.content.api.util.Elsewhere.command(bannedBy, userNameToBan, null,
                until, List.of(), bannedForMinutes != 0, bannedForMinutes == 0 ? "unban" : "ban",
                bannedBy.getGroupID(), false, List.of()), o -> {
            if (o.changed() == CharacterStore.Changed.REFUSED) {
                reply.accept("You can not ban a staff member of equal or greater rank.");
                return;
            }
            server.getGameLogger().addQuery(StaffLog.elsewhere(bannedBy, 11, o, bannedForMinutes == 0
                    ? userNameToBan + " was unbanned by " + bannedBy.getUsername()
                    : userNameToBan + " was banned by " + bannedBy.getUsername() + " "
                    + (bannedForMinutes == -1 ? "permanently" : " for " + bannedForMinutes + " minutes")));
            reply.accept(replyMessage);
        });
    }

    /**
     * GameDatabase.java:484-501, MySqlGameDatabase.java:254-268: those online kicked unless it is a lift, then every
     * character {@code LOWER(username) IN (…)} banned until the clock plus the minutes, -1 for good; a lift's 0 minutes
     * bans until now.
     */
    @Override
    public void banPlayersByUsernames(List<String> usernames, Player bannedBy, int minutes) {
        if (usernames == null || usernames.isEmpty()) {
            return;
        }
        List<String> notHere = new ArrayList<>();
        if (minutes != 0) {
            for (String username : usernames) {
                Player pl = bannedBy.getWorld().getPlayer(DataConversions.usernameToHash(username));
                if (pl != null) {
                    pl.unregister(UnregisterForcefulness.FORCED, "You have been banned by " + bannedBy.getUsername() + " "
                            + (minutes == -1 ? "permanently" : " for " + minutes + " minutes"));
                } else {
                    notHere.add(username);
                }
            }
        }
        long banUntil = minutes == -1 ? -1 : world().wallTime() + minutes * 60000L;
        ban(named(usernames), banUntil, notHere);
    }

    /**
     * The ban written for {@code entries}, each of {@code kickElsewhere} with it, the names upstream's world would have
     * kicked had they been online on it (GameDatabase.java:465-469, :490-493): kicked by whichever world holds its
     * session as the ban commits, so the login after the kick meets it.
     */
    private void ban(List<StaffIndex.Entry> entries, long until, List<String> kickElsewhere) {
        if (entries.isEmpty()) {
            return;
        }
        List<String> names = new ArrayList<>();
        for (StaffIndex.Entry e : entries) {
            e.banned = until;
            names.add(e.username);
        }
        sql().write(sql().store().banAll(names, until, kickElsewhere), "a ban");
    }

    /**
     * GameDatabase.java:503-505, MySqlGameDatabase.java:270-280 and MySqlQueries.java:170-173, an {@code UPDATE … JOIN}:
     * every mute key of the characters last logged in from the IP set to "0".
     */
    @Override
    public String unmutePlayersByLoginIp(String ip) {
        // Every login IP the IP's mute held, an IPv6 one's /56, a deliberate deviation (design §2, D-ipv6-sanction-prefix).
        java.util.Set<String> held = java.util.Set.copyOf(ClientAddresses.held(ip));
        for (StaffIndex.Entry e : index().scan()) {
            if (held.contains(e.loginIp)) {
                for (int type = 0; type < 2; type++) {
                    StaffIndex.CacheValue had = e.mute(type);
                    if (had != null) {
                        e.mute(type, new StaffIndex.CacheValue(had.type(), "0"));
                    }
                }
            }
        }
        sql().write(sql().store().clearMutesByLoginIp(ip), "an unmute by IP");
        return "Player(s) unmuted successfully";
    }

    /**
     * GameDatabase.java:416-418, MySqlGameDatabase.java:130-146, MySqlQueries.java:95: {@code LOWER(username) = LOWER(?)},
     * the name as the account spells it, its hash, former name and group; null for none.
     */
    @Override
    public PlayerFriend getProperUsernameCapitalization(String username) {
        StaffIndex.Entry e = index().lowerEquals(username);
        if (e == null) {
            return null;
        }
        PlayerFriend f = new PlayerFriend();
        f.playerName = e.username;
        f.playerHash = DataConversions.usernameToHash(f.playerName);
        f.groupId = e.groupId;
        f.formerName = formerName(f.playerName);
        return f;
    }

    /**
     * {@code players.former_name} (MySqlQueries.java:95, :141): the identity's, which the deployment's account index
     * holds, "" for one never renamed (mysql/patches/2023_02_01_former_names.sql:15).
     */
    private String formerName(String username) {
        fastrsc.server.social.Backbone.Account a = world().account.apply(username);
        return a == null ? "" : a.formerName();
    }

    /** GameDatabase.java:412-414, MySqlGameDatabase.java:117-127, MySqlQueries.java:156: {@code username like ?} as given. */
    @Override
    public boolean playerExists(String username) {
        return index().like(username) != null;
    }

    /** MySqlGameDatabase.java:149-161: {@code username like ?} escaped; the first by id, -1 for none. */
    @Override
    public int playerIdFromUsername(String username) {
        StaffIndex.Entry e = index().like(escapeLike(username));
        return e == null ? -1 : (int) e.id;
    }

    /**
     * MySqlGameDatabase.java:2374-2392, MySqlQueries.java:175: {@code username like ?} escaped; null for none. The SQL
     * pool's work reads the store.
     *
     * <p>Each address as the worlds write it ({@code ClientAddresses.canonical}); one that relates no one
     * ({@code ClientAddresses.relatable}: 0.0.0.0, none, one that does not read, and under {@code public_clients_only} any
     * not public) is answered as 127.0.0.1, so the commands' own tests (SuperModerator.java:287-309, :355-376) take the
     * other address for it, and call a character with neither webclient-only, in upstream's words:
     * a deliberate deviation (design §2, D-related-addresses).
     */
    @Override
    public PlayerIps playerIps(String username) {
        String loginIp;
        String creationIp;
        if (SqlLane.onWork()) {
            Optional<CharacterStore.PlayerIps> found;
            try {
                found = sql().playerIps(username);
            } catch (SqlLane.StoreFailure e) {
                throw failure(e);
            }
            if (found.isEmpty()) {
                return null;
            }
            loginIp = found.get().loginIp();
            creationIp = found.get().creationIp();
        } else {
            StaffIndex.Entry e = index().like(escapeLike(username));
            if (e == null) {
                return null;
            }
            loginIp = e.loginIp;
            creationIp = e.creationIp;
        }
        PlayerIps ips = new PlayerIps();
        ips.loginIp = relating(loginIp);
        ips.creationIp = relating(creationIp);
        return ips;
    }

    /** The address as it relates characters, or 127.0.0.1, upstream's address that relates none. */
    private String relating(String ip) {
        return ClientAddresses.relatable(ip, world().publicClientsOnly) ? ClientAddresses.canonical(ip) : "127.0.0.1";
    }

    /**
     * MySqlGameDatabase.java:2394-2435, MySqlQueries.java:176-178: every character whose login or creation IP is one of the
     * two, by id; a mute key's value where it has one, else 0. The SQL pool's work reads the store. Upstream's
     * {@code LIKE '%ip%'} also takes every address holding the text (1.2.3.4 takes 11.2.3.45); here the address alone, as
     * the worlds write it, an IPv6 one by its /64, and an address that relates no one
     * ({@code ClientAddresses.relatable}) is matched against nothing: a deliberate deviation (design §2, D-related-addresses).
     */
    @Override
    public LinkedPlayer[] linkedPlayers(String loginIp, String creationIp) {
        List<LinkedPlayer> out = new ArrayList<>();
        java.util.Set<String> ips = new java.util.LinkedHashSet<>();
        for (String ip : new String[] {loginIp, creationIp}) {
            if (ClientAddresses.relatable(ip, world().publicClientsOnly)) {
                ips.add(ClientAddresses.canonical(ip));
            }
        }
        if (ips.isEmpty()) {
            return new LinkedPlayer[0];
        }
        if (SqlLane.onWork()) {
            List<CharacterStore.LinkedPlayer> found;
            try {
                found = sql().linkedPlayers(List.copyOf(ips));
            } catch (SqlLane.StoreFailure e) {
                throw failure(e);
            }
            for (CharacterStore.LinkedPlayer f : found) {
                out.add(linked((int) f.id(), f.username(), f.banned(), f.groupId(), f.globalMute(), f.muteExpires()));
            }
        } else {
            for (StaffIndex.Entry e : index().scan()) {
                if (ips.contains(e.loginIp) || ips.contains(e.creationIp)) {
                    out.add(linked((int) e.id, e.username, e.banned, e.groupId, e.globalMute == null ? null : cacheLong(e.globalMute.value()),
                            e.muteExpires == null ? null : cacheLong(e.muteExpires.value())));
                }
            }
        }
        return out.toArray(new LinkedPlayer[0]);
    }

    private static LinkedPlayer linked(int id, String username, long banned, int groupId, Long globalMute, Long muteExpires) {
        LinkedPlayer l = new LinkedPlayer();
        l.id = id;
        l.username = username;
        l.banned = banned;
        l.group_id = groupId;
        if (globalMute != null) {
            l.global_mute = globalMute;
        }
        if (muteExpires != null) {
            l.mute_expires = muteExpires;
        }
        return l;
    }

    /** GameDatabase.java:1141-1143, MySqlQueries.java:216: the character's tile; nothing for no character of the id. */
    @Override
    public void updatePlayerLocation(int playerId, Point newLocation) {
        StaffIndex.Entry e = index().byId(playerId);
        if (e != null) {
            sql().write(sql().store().moveCharacter(e.username, e.id, newLocation.getX(), newLocation.getY()), "a moved character");
        }
    }

    /**
     * PlayerService.java:232-243, :299-310: the saved inventory (0) or bank (2) of the character
     * {@link #playerIdFromUsername} finds, in slot order, each item remembered where it is stored; "Could not find
     * player." for none. It is read after the removals of the character the plugin has made ({@link #settled}). Live, a
     * plugin gives its ticks back until the store answers; in lockstep and test mode the tick waits, as upstream's game
     * thread waits for the plugin's query.
     */
    public List<Item> retrieve(fastrsc.content.api.model.world.World world, String username, int container) {
        int id = playerIdFromUsername(username);
        if (id == -1) {
            throw new GameDatabaseException(GameDatabase.class, "Could not find player.");
        }
        // Waited for so the read follows the removals; whether the store refused one is StoredWrites' to say.
        var _ = settled(id);
        StaffIndex.Entry e = index().byId(id);
        Optional<CharacterRow> row;
        try {
            row = awaited(sql().store().load(e.username)).filter(r -> r.id() != 0);
        } catch (SqlLane.StoreFailure f) {
            throw failure(f);
        }
        List<Item> out = new ArrayList<>();
        if (row.isEmpty()) {
            return out;
        }
        List<CharacterRow.Slot> slots = container == 0 ? row.get().inventory() : row.get().bank();
        for (CharacterRow.Slot s : slots) {
            fastrsc.server.model.player.Item item = new fastrsc.server.model.player.Item(s.id(), s.amount(), s.noted(), s.wielded());
            stored.put(item, new Stored(e.id, e.username, container, s));
            out.add(Item.of(world, item));
        }
        return out;
    }

    /** The store's answer: the tick waits for it in lockstep and test mode, on the SQL pool's work and outside a plugin. */
    private <T> T awaited(CompletableFuture<T> f) {
        fastrsc.content.runtime.Script s = fastrsc.content.runtime.Script.running();
        if (!sql().waits() && !SqlLane.onWork() && s != null) {
            while (!f.isDone()) {
                s.pause(1);
            }
        }
        return SqlLane.answer(f);
    }

    /**
     * The removals from a character's stored rows each plugin has asked of the store and not yet waited for, by the
     * character's id: whether the store refused any, a world holding the character (D-stored-writes-held). Upstream's
     * statements have run before the plugin's next line (MySqlGameDatabase.java:2064-2074, :2117-2129, :2184-2213).
     */
    private final Map<fastrsc.content.runtime.Script, Map<Long, CompletableFuture<Boolean>>> removals = new java.util.WeakHashMap<>();

    /**
     * {@code write}, a removal from the stored rows of character {@code characterId}, asked of the store for the running
     * plugin. A refusal because a world holds the character is its answer, which {@link #settled} gives, not a failure:
     * a deliberate deviation (design §2, D-stored-writes-held).
     */
    private void removal(long characterId, CompletableFuture<Void> write, String what) {
        CompletableFuture<Boolean> refused = write.handle((v, e) -> e != null && held(e));
        sql().write(write.exceptionallyCompose(e -> held(e) ? CompletableFuture.completedFuture(null) : CompletableFuture.failedFuture(e)), what);
        fastrsc.content.runtime.Script s = fastrsc.content.runtime.Script.running();
        if (s != null) {
            removals.computeIfAbsent(s, k -> new HashMap<>()).merge(characterId, refused, (a, b) -> a.thenCombine(b, Boolean::logicalOr));
        }
    }

    private static boolean held(Throwable e) {
        Throwable cause = e instanceof java.util.concurrent.CompletionException && e.getCause() != null ? e.getCause() : e;
        return cause instanceof fastrsc.server.persist.SessionHeld;
    }

    /**
     * Waits for the removals from character {@code characterId} the running plugin has asked for, as {@link #retrieve}
     * waits for its load: whether the store refused any.
     */
    @CheckResult
    public boolean settled(long characterId) {
        fastrsc.content.runtime.Script s = fastrsc.content.runtime.Script.running();
        Map<Long, CompletableFuture<Boolean>> asked = s == null ? null : removals.get(s);
        CompletableFuture<Boolean> answered = asked == null ? null : asked.remove(characterId);
        if (asked != null && asked.isEmpty()) {
            removals.remove(s);
        }
        return answered != null && awaited(answered);
    }

    /** GameDatabase.java:538-540, MySqlGameDatabase.java:2064-2074: the item's stored row gone, whoever holds it. */
    @Override
    public void itemPurge(Item item) {
        Stored s = stored.remove(item.engine());
        if (s != null) {
            removal(s.characterId, sql().store().removeItem(s.username, s.characterId, s.container, s.loaded), "a purged item");
        }
    }

    /** GameDatabase.java:1092-1094, MySqlQueries.java:121, a {@code DELETE … JOIN}: the item, if the character's inventory holds it. */
    @Override
    public void inventoryRemove(int playerDatabaseId, Item item) {
        remove(playerDatabaseId, item, 0);
    }

    /** GameDatabase.java:1096-1098, MySqlQueries.java:112, a {@code DELETE … JOIN}: the item, if the character's bank holds it. */
    @Override
    public void bankRemove(int playerDatabaseId, Item item) {
        remove(playerDatabaseId, item, 2);
    }

    private void remove(int playerDatabaseId, Item item, int container) {
        Stored s = stored.get(item.engine());
        if (s != null && s.characterId == playerDatabaseId && s.container == container) {
            stored.remove(item.engine());
            removal(s.characterId, sql().store().removeItem(s.username, s.characterId, container, s.loaded), "a removed item");
        }
    }

    /**
     * GameDatabase.java:1100-1102, MySqlGameDatabase.java:2198-2213, MySqlQueries.java:113, an {@code UPDATE … JOIN}:
     * "StackIsZero" for a removal leaving none, else the bank's stack of the character set to what is left.
     */
    @Override
    public void bankRemovePartialStack(int playerDatabaseId, Item item, int amountToRemove) {
        if (item.getAmount() - amountToRemove < 1) {
            throw new GameDatabaseException(GameDatabase.class, "StackIsZero");
        }
        Stored s = stored.get(item.engine());
        if (s != null && s.characterId == playerDatabaseId && s.container == 2) {
            int left = item.getAmount() - amountToRemove;
            removal(s.characterId, sql().store().setItemAmount(s.username, s.characterId, 2, s.loaded, left), "a bank stack");
            // Stored as cut, so a second cut of the item sets the amount again from the item's, as upstream's does.
            CharacterRow.Slot l = s.loaded;
            stored.put(item.engine(), new Stored(s.characterId, s.username, 2, new CharacterRow.Slot(l.slot(), l.id(), left, l.noted(), l.wielded())));
        }
    }
}
