package fastrsc.launcher;

import java.util.List;
import java.util.Properties;

/**
 * The window's choices kept in the launcher's settings across restarts: the realm, the character (one for every realm, as
 * a character is in every realm) and each realm's client (as a client may not play every realm). A choice no longer
 * offered gives way to the window's default, and stays kept for when it is offered again.
 */
final class Remembered {

    private final Properties settings;

    Remembered(Properties settings) {
        this.settings = settings;
    }

    /** The realm chosen last; null for none. */
    String realm() {
        return settings.getProperty("realm");
    }

    /** {@code key} kept as the realm: true when that changed the settings. */
    boolean realm(String key) {
        return keep("realm", key);
    }

    /** The character chosen last, in any realm; null for none. */
    String character() {
        return settings.getProperty("character");
    }

    /** {@code name} kept as the character: true when that changed the settings. */
    boolean character(String name) {
        return keep("character", name);
    }

    /** The client chosen last in {@code realm}, by id; null for none. */
    String client(String realm) {
        return settings.getProperty("client." + realm);
    }

    /** Client {@code id} kept as {@code realm}'s: true when that changed the settings. */
    boolean client(String realm, String id) {
        return keep("client." + realm, id);
    }

    /** {@code kept} when {@code offered} holds it, any case; else the first offered; null for none offered. */
    static String pick(List<String> offered, String kept) {
        int i = index(offered, kept);
        return i >= 0 ? offered.get(i) : offered.isEmpty() ? null : offered.getFirst();
    }

    /** Where {@code offered} holds {@code kept}, any case; -1 for nowhere. */
    static int index(List<String> offered, String kept) {
        for (int i = 0; kept != null && i < offered.size(); i++) {
            if (offered.get(i).equalsIgnoreCase(kept)) {
                return i;
            }
        }
        return -1;
    }

    private boolean keep(String key, String value) {
        return !value.equals(settings.setProperty(key, value));
    }
}
