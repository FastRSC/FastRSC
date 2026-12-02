package fastrsc.server;

import fastrsc.server.model.GameWorld;

/** A booted server's world, for tests that drive it on its game thread ({@link GameServer#call}). */
public final class WorldAccess {

    private WorldAccess() {}

    public static GameWorld world(GameServer server) {
        return server.world();
    }
}
