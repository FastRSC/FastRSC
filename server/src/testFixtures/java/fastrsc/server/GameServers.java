package fastrsc.server;

import fastrsc.server.model.GameWorld;

/** A running world's state for the tests of other modules: read and changed on its game thread alone ({@link GameServer#call}). */
public final class GameServers {

    private GameServers() {}

    public static GameWorld world(GameServer server) {
        return server.world();
    }
}
