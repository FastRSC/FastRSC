package fastrsc.server.persist;

/**
 * A session claim refused because another world holds the character's session for a map login, a character played from
 * the map (docs/2026-11-24-world-map.md §7.8), which a direct login takes over once that world has logged it out.
 * Nothing was claimed. A deliberate deviation (design §2, D-map-control).
 */
public final class HeldByMap extends RuntimeException {

    /** The world that holds it. */
    public final int world;

    public HeldByMap(int world) {
        super("held by a map login on world " + world, null, false, false);
        this.world = world;
    }
}
