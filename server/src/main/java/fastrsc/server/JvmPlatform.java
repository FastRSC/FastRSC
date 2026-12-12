package fastrsc.server;

import fastrsc.server.model.GameWorld;
import fastrsc.server.net.SocketTransport;
import fastrsc.server.net.Transport;
import fastrsc.server.player.Captcha;
import fastrsc.server.player.SleepWords;
import fastrsc.server.player.SleepwordSettings;
import java.io.IOException;
import java.nio.file.Path;
import java.util.List;
import java.util.function.Consumer;

/** {@link Platform#jvm}. */
final class JvmPlatform implements Platform {

    @Override
    public Transport transport(Settings settings, Consumer<String> log) {
        SocketTransport sockets = new SocketTransport(settings.testCapability(), log);
        sockets.trust(settings.clientAddresses());
        sockets.bindTo(settings.bindAddress().orElse(null));
        if (settings.clientAddresses().publicOnly() && settings.bindAddress().isEmpty()) {
            // A port bound to every interface takes connections that pass no proxy: from the LAN or the box, where an
            // operator-local account's name plays unrecorded. Told, not refused: a deliberate deviation (design §2, D-public-clients).
            log.accept("WARNING public_clients_only is on and bind_address is unset: the game, WebSocket and bot transport ports"
                    + " bind every interface; set bind_address to the address the proxy reaches them at, 127.0.0.1 behind one on the box");
        }
        return sockets;
    }

    @Override
    public void opened(GameServer world, Transport transport) throws java.io.IOException {
        world.openSockets((SocketTransport) transport);
    }

    @Override
    public void holdWakes() {
        SocketTransport.holdWakes();
    }

    @Override
    public void wakeHeld() {
        SocketTransport.wakeHeld();
    }

    @Override
    public void live(GameServer world) {
        world.keepReports();
    }

    @Override
    public SleepWords sleepWords(GameWorld world, Path dataRoot, SleepwordSettings sleepwords) {
        return new Captcha(world, dataRoot, sleepwords);
    }

    @Override
    public List<PluginCensus.Instance> plugins(Path dataRoot) throws IOException {
        return PluginCensus.instances(dataRoot.resolve("plugins.jar"));
    }
}
