package fastrsc.content.api.plugins;

import fastrsc.content.api.Server;

/** Upstream's {@code AbstractRegistrar} (com/openrsc/server/plugins/AbstractRegistrar.java), as ported content reaches it: a stub throws until it is built. */
public abstract class AbstractRegistrar {

    public abstract void init(Server server);
}
