package fastrsc.content.api.io;

/** Upstream's {@code WorldLoader} (com/openrsc/server/io/WorldLoader.java), as content reaches it: the world's reload. */
public class WorldLoader {

    private final fastrsc.server.action.Content.Engine engine;

    public WorldLoader(fastrsc.server.action.Content.Engine engine) {
        this.engine = engine;
    }

    /**
     * WorldLoader.java:452-555, which {@code ::reloadworld} runs in play (Admins.java:263-265): the landscape read again
     * from the map files under the data root, with every scenery and boundary's collision kept on it
     * ({@code GameWorld.reloadLandscape}), a deliberate deviation (design §2, U120). The read takes the tick it runs in.
     */
    public void loadWorld() {
        fastrsc.server.model.GameWorld world = engine.world();
        fastrsc.world.map.Landscape mapOnly;
        try {
            mapOnly = fastrsc.world.map.WorldMap.landscape(engine.dataRoot(), world.config, world.image.definitions());
        } catch (java.io.IOException e) {
            throw new java.io.UncheckedIOException(e);
        }
        world.reloadLandscape(mapOnly);
    }
}
