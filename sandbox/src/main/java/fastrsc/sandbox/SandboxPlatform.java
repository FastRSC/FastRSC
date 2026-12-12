package fastrsc.sandbox;

import fastrsc.server.GameServer;
import fastrsc.server.Platform;
import fastrsc.server.PluginCensus;
import fastrsc.server.Settings;
import fastrsc.server.model.GameWorld;
import fastrsc.server.net.MemoryTransport;
import fastrsc.server.net.Transport;
import fastrsc.server.player.SleepWords;
import fastrsc.server.player.SleepwordSettings;
import fastrsc.server.player.UnpaintedSleepWords;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.function.Consumer;

/**
 * A world with no sockets, files of its own or AWT: its connections the host's ({@link MemoryTransport}), nothing kept
 * of itself, its sleep words unpainted.
 */
final class SandboxPlatform implements Platform {

    private MemoryTransport transport;

    MemoryTransport memory() {
        return transport;
    }

    @Override
    public Transport transport(Settings settings, Consumer<String> log) {
        transport = new MemoryTransport(log);
        return transport;
    }

    @Override
    public void opened(GameServer world, Transport transport) {}

    @Override
    public void holdWakes() {}

    @Override
    public void wakeHeld() {}

    @Override
    public void live(GameServer world) {}

    @Override
    public SleepWords sleepWords(GameWorld world, Path dataRoot, SleepwordSettings sleepwords) {
        return new UnpaintedSleepWords(world, dataRoot, sleepwords);
    }

    /** The census a bundle carries ({@link WorldBundle}), else that of the data root's {@code plugins.jar}. */
    @Override
    public List<PluginCensus.Instance> plugins(Path dataRoot) throws IOException {
        Path census = dataRoot.resolve(PluginCensus.FILE);
        return Files.isRegularFile(census) ? PluginCensus.parse(Files.readString(census, StandardCharsets.UTF_8))
                : PluginCensus.instances(dataRoot.resolve("plugins.jar"));
    }
}
