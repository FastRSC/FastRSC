package fastrsc.content.api.net;

import java.util.HashMap;

/**
 * Upstream's {@code RSCPacketFilter} (com/openrsc/server/net/RSCPacketFilter.java): a view of the engine's
 * ({@code PacketFilter}), which the server makes as it boots.
 */
public class RSCPacketFilter {

    private final fastrsc.server.model.GameWorld world;
    private final java.util.function.Supplier<java.util.List<fastrsc.server.model.player.Player>> players;

    /** @param players the world's players online, the engine's list */
    public RSCPacketFilter(fastrsc.server.model.GameWorld world,
            java.util.function.Supplier<java.util.List<fastrsc.server.model.player.Player>> players) {
        this.world = world;
        this.players = players;
    }

    /** RSCPacketFilter.java:142-147, the engine's: every ban forgotten, {@code ipbans.txt} read again. */
    public void reloadIpBans() {
        world.packetFilter.reloadIpBans();
    }

    /** RSCPacketFilter.java:149-154, the engine's. */
    public void reloadIpMutes() {
        world.packetFilter.reloadIpMutes();
    }

    /** RSCPacketFilter.java:198-259, the engine's: {@code until} in wall ms, -1 for good, 0 lifted. */
    public void ipBanHost(String hostAddress, long until, String reason) {
        world.packetFilter.ipBanHost(hostAddress, until, reason);
    }

    /** RSCPacketFilter.java:261-323, the engine's. */
    public void ipMuteHost(String hostAddress, long until, String reason) {
        world.packetFilter.ipMuteHost(hostAddress, until, reason);
    }

    /** RSCPacketFilter.java:519-531: switched off upstream, so it cleans nothing. */
    public int cleanIdleConnections() {
        return 0;
    }

    /**
     * RSCPacketFilter.java:533-560, the engine's: the host's connections that no player online from it holds forgotten,
     * and how many.
     */
    public int cleanIdleConnections(String hostAddress) {
        return world.packetFilter.cleanIdleConnections(hostAddress);
    }

    /** RSCPacketFilter.java:716-726, the engine's: every IP ban forgotten, the file left as it is; how many there were. */
    public int clearAllIpBans() {
        return world.packetFilter.clearAllIpBans();
    }

    /** RSCPacketFilter.java:732-742, the engine's. */
    public int clearAllIpMutes() {
        return world.packetFilter.clearAllIpMutes();
    }

    /** RSCPacketFilter.java:623-643: the host's connections in the last second, the engine's. */
    public int getConnectionsPerSecond(String hostAddress) {
        return world.packetFilter.connectionsPerSecond(hostAddress);
    }

    /** RSCPacketFilter.java:668-672: the host's open connections, the engine's. */
    public int getConnectionCount(String hostAddress) {
        return world.packetFilter.connectionCount(hostAddress);
    }

    /**
     * RSCPacketFilter.java:744-774: each host's tracked players dropped that are not online from it, the engine's; the
     * number of hosts any was dropped from.
     */
    public int recalculateLoggedInCounts() {
        return world.packetFilter.recalculateLoggedIn((usernameHash, host) -> {
            for (fastrsc.server.model.player.Player p : players.get()) {
                if (p.usernameHash == usernameHash) {
                    return host.equals(p.loginIp);
                }
            }
            return false;
        });
    }

    /** RSCPacketFilter.java:702-710: the players logged in from the host, the engine's. */
    public int getPlayersCount(String hostAddress) {
        return world.packetFilter.playersCount(hostAddress);
    }

    /** RSCPacketFilter.java:712-714: the map itself, the engine's. */
    public HashMap<String, Long> getIpBans() {
        return world.packetFilter.ipBans();
    }

    /** RSCPacketFilter.java:728-730: the map itself, the engine's. */
    public HashMap<String, Long> getIpMutes() {
        return world.packetFilter.ipMutes();
    }

    /** The host's ban or mute as a staff command's reach test reads it ({@code PacketFilter.heldForReach}). */
    public java.util.concurrent.CompletableFuture<Long> heldForReach(boolean mute, String host) {
        return world.packetFilter.heldForReach(mute, host);
    }
}
