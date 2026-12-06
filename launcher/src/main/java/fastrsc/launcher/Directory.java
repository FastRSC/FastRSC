package fastrsc.launcher;

import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Locale;

/**
 * What the website said last (docs/launcher-tunnel.md §2): the realms, their worlds with each one's population and link,
 * and the user's characters. Immutable; the launcher polls a new one.
 */
record Directory(List<SiteApi.Realm> realms, List<SiteApi.World> worlds, SiteApi.Me me) {

    static final Directory EMPTY = new Directory(List.of(), List.of(), null);

    /** A world the launcher can carry a login to: its number, realm, population, whether full, and its JVM's link. */
    record World(int world, String realm, boolean live, int players, boolean full, String link) {}

    /** The worlds of {@code realm} that have a link, the busiest first. */
    List<World> worlds(String realm) {
        List<World> out = new ArrayList<>();
        if (me == null) {
            return out;
        }
        for (SiteApi.World w : worlds) {
            if (!w.realm().equalsIgnoreCase(realm)) {
                continue;
            }
            String link = me.link(w.world());
            if (link != null) {
                out.add(new World(w.world(), w.realm(), w.live(), w.players(), w.full(), link));
            }
        }
        out.sort(Comparator.comparing((World w) -> !w.live()).thenComparing(w -> -w.players()).thenComparing(World::world));
        return out;
    }

    World world(String realm, int number) {
        for (World w : worlds(realm)) {
            if (w.world() == number) {
                return w;
            }
        }
        return null;
    }

    /**
     * The world {@code default} names now in {@code realm}: the busiest live world that is not full, else the busiest
     * live one; null for none.
     */
    World defaultWorld(String realm) {
        World live = null;
        for (World w : worlds(realm)) {
            if (w.live() && !w.full()) {
                return w;
            }
            if (w.live() && live == null) {
                live = w;
            }
        }
        return live;
    }

    /** The user's character named {@code name}, its case ignored, as the website names it; null for none. */
    String character(String name) {
        if (me == null) {
            return null;
        }
        for (SiteApi.Character c : me.characters()) {
            if (c.account().equalsIgnoreCase(name)) {
                return c.account();
            }
        }
        return null;
    }

    /** The user's character named {@code name} in {@code realm}, its case ignored, as the website names it; null for none. */
    String character(String name, String realm) {
        if (me == null) {
            return null;
        }
        for (SiteApi.Character c : me.characters()) {
            if (c.account().equalsIgnoreCase(name) && c.realm().equalsIgnoreCase(realm)) {
                return c.account();
            }
        }
        return null;
    }

    /** The user's characters' names, each once. */
    List<String> characterNames() {
        return characterNames(null);
    }

    /** The user's characters' names in {@code realm} (every realm's for null), each once. */
    List<String> characterNames(String realm) {
        List<String> out = new ArrayList<>();
        if (me != null) {
            for (SiteApi.Character c : me.characters()) {
                if ((realm == null || c.realm().equalsIgnoreCase(realm))
                        && out.stream().noneMatch(n -> n.equalsIgnoreCase(c.account()))) {
                    out.add(c.account());
                }
            }
        }
        return out;
    }

    /** Where {@code name} is online now: the world, or null. */
    Integer online(String name) {
        if (me == null) {
            return null;
        }
        for (SiteApi.Character c : me.characters()) {
            if (c.account().equalsIgnoreCase(name) && c.online() != null) {
                return c.online();
            }
        }
        return null;
    }

    List<String> realmKeys() {
        List<String> out = new ArrayList<>();
        for (SiteApi.Realm r : realms) {
            out.add(r.key());
        }
        return out;
    }
}
