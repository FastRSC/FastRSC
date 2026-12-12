package fastrsc.sandbox;

import fastrsc.server.Platform;
import fastrsc.server.Settings;
import fastrsc.server.WorldHost;
import fastrsc.server.persist.WorldStore;
import fastrsc.server.social.Backbone;
import fastrsc.server.social.LocalBackbone;
import fastrsc.server.social.Notice;
import fastrsc.server.social.Peer;
import fastrsc.world.config.ServerConfig;
import java.nio.file.Path;
import java.util.List;
import java.util.function.LongFunction;
import java.util.function.LongSupplier;
import java.util.function.Supplier;

/** A world on its own with nothing outside its host: its characters in memory, its socials its own. */
final class SandboxHost implements WorldHost {

    final SandboxPlatform platform = new SandboxPlatform();
    private final MemoryStore store = new MemoryStore();

    @Override
    public boolean hostsStore() {
        return true;
    }

    @Override
    public WorldStore store(ServerConfig config, Settings settings, Path dataRoot, LongSupplier now) {
        return store;
    }

    @Override
    public Backbone backbone(List<Backbone.Account> accounts, LongFunction<Peer> local, Supplier<List<Peer>> players,
            Notice.Receiver receiver) {
        LocalBackbone b = new LocalBackbone(accounts, local);
        b.receiver(receiver);
        return b;
    }

    @Override
    public Platform platform() {
        return platform;
    }
}
