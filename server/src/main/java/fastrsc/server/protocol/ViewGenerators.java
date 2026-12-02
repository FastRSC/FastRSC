package fastrsc.server.protocol;

import fastrsc.server.model.GameWorld;

/** A world's view generators, one per family, each made as the first client of its family needs it. Game thread. */
public final class ViewGenerators {

    private final GameWorld world;
    private final ViewGenerator[] byFamily = new ViewGenerator[ClientProfile.Family.values().length];

    public ViewGenerators(GameWorld world) {
        this.world = world;
    }

    public ViewGenerator of(ClientProfile profile) {
        int f = profile.family().ordinal();
        ViewGenerator g = byFamily[f];
        if (g == null) {
            g = byFamily[f] = Codecs.viewGenerator(profile.family(), world);
        }
        return g;
    }
}
