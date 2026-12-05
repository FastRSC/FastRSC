package fastrsc.content.api.plugins.menu;

import fastrsc.server.Unreachable;

/** Upstream's {@code Option} (com/openrsc/server/plugins/menu/Option.java), kept for {@code TaskPlugin}'s signature, as {@link Menu} is. */
public abstract class Option {

    public Option(String string) {
        throw new Unreachable("no achievement is loaded (Server.java:427-429), so TaskPlugin makes no Menu option");
    }

    public abstract void action();
}
