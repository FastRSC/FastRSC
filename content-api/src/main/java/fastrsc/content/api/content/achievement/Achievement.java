package fastrsc.content.api.content.achievement;

import fastrsc.server.Unreachable;

/**
 * Upstream's {@code Achievement} (com/openrsc/server/content/achievement/Achievement.java), kept for {@code TaskPlugin}'s
 * signature: none is ever made, as upstream never loads them (Server.java:427-429).
 */
public class Achievement {

    public String getName() {
        throw new Unreachable("no achievement is loaded (Server.java:427-429), so none has a name to give");
    }
}
