package fastrsc.web.map;

import openrsc.mapbake.BakedTree;

/**
 * Where a realm's map is served, content-addressed: {@code /c/<key>/<hash>/}, {@code hash} its bake's
 * ({@link BakedTree}), a hash of every file it serves. What a root serves never changes, so it may be cached for good;
 * a new bake is a new root, which the service takes up when it starts.
 */
record RealmAddress(String key, BakedTree tree) {

    /** The path the realm's assets are served under, {@code /c/<key>/<hash>}. */
    String root() {
        return prefix() + tree.hash();
    }

    String prefix() {
        return "/c/" + key + "/";
    }

    /** Whether its bake holds the 3D world. */
    boolean has3d() {
        return tree.info().has3d();
    }

    /** Whether {@code hash} is the root this service serves the realm under. */
    boolean serves(String hash) {
        return tree.hash().equals(hash);
    }
}
