package fastrsc.server;

import fastrsc.server.model.GameWorld;
import fastrsc.server.net.Transport;
import fastrsc.server.player.SleepWords;
import fastrsc.server.player.SleepwordSettings;
import java.io.IOException;
import java.nio.file.Path;
import java.util.List;
import java.util.function.Consumer;

/**
 * What a world runs on besides its data root and its host's store and socials: its connections, a live world's reports
 * of itself, its sleep words' pictures, and the census of its plugin classes. {@link #jvm} is a server's: its sockets, with the WebSocket port and the bot
 * transport beside them, its crash reports, carrier watch and inbound log on disk, and its sleep words drawn with AWT.
 * A host that has none of these gives its own ({@link WorldHost#platform}); a world reaches each only through here, so
 * a build without them leaves them out whole.
 */
public interface Platform {

    /** A server's: the JVM's sockets, files and AWT. */
    static Platform jvm() {
        return new JvmPlatform();
    }

    /** The world's transport, before the world starts it on its game port. */
    Transport transport(Settings settings, Consumer<String> log);

    /** What the world serves on besides {@code transport}, now that it is started; the world's game thread has not begun. */
    void opened(GameServer world, Transport transport) throws java.io.IOException;

    /**
     * The game thread is about to hand a tick's bytes to one connection after another, until {@link #wakeHeld}
     * ({@code SocketTransport.holdWakes}).
     */
    void holdWakes();

    /** The tick's bytes are all handed over. */
    void wakeHeld();

    /** A world without the test capability, as it boots: what it keeps of itself for its operator. */
    void live(GameServer world);

    /** The world's sleep words, as {@code sleepwords} asks for them. */
    SleepWords sleepWords(GameWorld world, Path dataRoot, SleepwordSettings sleepwords);

    /** The plugin classes upstream acts on as it loads {@code dataRoot}'s {@code plugins.jar}, in load order ({@link PluginCensus}). */
    List<PluginCensus.Instance> plugins(Path dataRoot) throws IOException;
}
