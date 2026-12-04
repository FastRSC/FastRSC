package openrsc.bot.core.net;

import io.netty.buffer.Unpooled;
import java.io.IOException;
import java.net.URI;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import openrsc.bot.core.login.PreLoginConfigs;
import openrsc.bot.core.login.PreLoginConfigsRequest;
import openrsc.botlink.BotLink;
import openrsc.botlink.Channel;
import openrsc.botlink.LinkPool;
import openrsc.botlink.TokenFile;
import org.jetbrains.annotations.Nullable;

/**
 * Logins as channels of a fastrsc server JVM's bot links, on one of its worlds. Each account opens on the links of the
 * session token the token file names for it: one pool of links a token, connected on its first open. An answer other
 * than OK is the login code a socket's login would have read, and opens no channel. Thread-safe.
 */
public final class BotChannels implements AutoCloseable {

    /** A login's answer: its code, and the channel's endpoint when the code is a success. */
    public record Opened(int code, @Nullable Endpoint endpoint) {}

    private final URI uri;
    private final BotLink.Options options;
    private final int maxLinks;
    private final TokenFile tokens;
    private final @Nullable Integer world;
    private final Map<String, LinkPool> pools = new ConcurrentHashMap<>();
    private volatile @Nullable Integer resolved;

    /**
     * @param maxLinks the most links a session token's pool connects
     * @param world the world the accounts open on; null for the one {@link #worldOf} finds
     */
    public BotChannels(URI uri, BotLink.Options options, int maxLinks, TokenFile tokens, @Nullable Integer world) {
        this.uri = uri;
        this.options = options;
        this.maxLinks = maxLinks;
        this.tokens = tokens;
        this.world = world;
    }

    public URI uri() {
        return uri;
    }

    /** Links up, over every session's pool. */
    public int links() {
        return pools.values().stream().mapToInt(LinkPool::links).sum();
    }

    /**
     * Opens {@code username}'s channel.
     *
     * @param limits what the custom login packet carries after its uid
     * @throws IOException when the token file has none for the account, or no link could carry the open
     */
    public Opened open(String username, int clientVersion, byte[] limits) throws IOException {
        String token = tokens.token(username);
        if (token == null) {
            throw new IOException("no session token for " + username + " in the token file");
        }
        LinkPool pool = pool(token);
        try {
            Channel c = pool.open(new BotLink.OpenRequest(world(pool), clientVersion, username, 0L, limits));
            return new Opened(c.code(), Endpoint.of(c));
        } catch (BotLink.OpenRefused e) {
            return new Opened(e.code(), null);
        }
    }

    /** The world's configs, as a WELCOME carries them: what a configs request on a socket is answered. */
    public PreLoginConfigs configs() throws IOException {
        byte[] frame = anyPool().welcome().configs();
        if (frame.length < 3 || (frame[2] & 0xFF) != PreLoginConfigsRequest.OPCODE) {
            throw new IOException("WELCOME carries no configs frame (" + frame.length + " bytes)");
        }
        return PreLoginConfigs.parse(Unpooled.wrappedBuffer(frame, 3, frame.length - 3));
    }

    /** The world the accounts open on, connecting a link to ask the server when it is not given. */
    public int world() throws IOException {
        return world(anyPool());
    }

    private int world(LinkPool pool) throws IOException {
        if (world != null) {
            return world;
        }
        Integer w = resolved;
        if (w == null) {
            resolved = w = worldOf(uri, pool.welcome().worlds());
        }
        return w;
    }

    /**
     * The world a link URI names: the number its path ends in ({@code wss://host/ws/<world>}) when the JVM runs it, else
     * the JVM's one world.
     *
     * @throws IOException when the JVM runs several worlds and the URI names none of them
     */
    public static int worldOf(URI uri, List<Integer> worlds) throws IOException {
        String path = uri.getPath() == null ? "" : uri.getPath();
        String last = path.substring(path.lastIndexOf('/') + 1);
        if (!last.isEmpty() && last.chars().allMatch(Character::isDigit) && last.length() < 10) {
            int named = Integer.parseInt(last);
            if (worlds.contains(named)) {
                return named;
            }
        }
        if (worlds.size() == 1) {
            return worlds.getFirst();
        }
        throw new IOException(uri + " names no world of the JVM's " + worlds + ": name the world");
    }

    private LinkPool anyPool() throws IOException {
        if (!pools.isEmpty()) {
            return pools.values().iterator().next();
        }
        var sessions = tokens.sessions();
        if (sessions.isEmpty()) {
            throw new IOException("the token file holds no session token");
        }
        return pool(sessions.iterator().next());
    }

    private LinkPool pool(String token) {
        return pools.computeIfAbsent(token, t -> new LinkPool(uri, t, options, maxLinks));
    }

    @Override
    public void close() {
        pools.values().forEach(LinkPool::close);
        pools.clear();
    }
}
