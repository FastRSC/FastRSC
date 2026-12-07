package fastrsc.launcher;

import fastrsc.server.login.RsaKeys;
import fastrsc.server.net.ChannelFrames;
import java.io.IOException;
import java.io.InputStream;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.KeyFactory;
import java.security.interfaces.RSAPrivateKey;
import java.security.interfaces.RSAPublicKey;
import java.security.spec.PKCS8EncodedKeySpec;
import java.security.spec.X509EncodedKeySpec;
import java.util.ArrayList;
import java.util.Base64;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Consumer;
import java.util.function.Supplier;
import openrsc.botlink.BotLink;
import openrsc.botlink.Channel;
import openrsc.botlink.LinkPool;

/**
 * The launcher as the local server every client connects to (docs/launcher-tunnel.md): a port a realm, the website's
 * worlds and characters polled, the characters' files, and a link to each world JVM a login needs. The window and the
 * headless {@code tunnel} mode each run one.
 */
final class Tunnel implements GameSession.Backend, HttpApi.Backend, AutoCloseable {

    /** The first realm's port: the stock clients' own (upstream's {@code server_port}), so they need no setting. */
    static final int FIRST_PORT = 43594;
    /** The bot transport's ERROR for a JVM that is stopping (docs/bot-transport.md §12.2). */
    static final int ERROR_STOPPING = 7;

    private final SiteApi api;
    private final Supplier<String> session;
    private final MachineToken token;
    private final Characters characters;
    private final Consumer<String> log;
    private final RsaKeys rsa = launcherKeys();
    private volatile Directory directory = Directory.EMPTY;
    private final Map<String, LocalPort> ports = new ConcurrentHashMap<>();
    private final BotLink.Options linkOptions;
    /**
     * A JVM's links at most: the server's links a host ({@code bot_transport_max_links_per_ip}, docs/bot-transport.md §3.8),
     * 256 channels each, so 1,024 clients a realm, past the online limit's 300 a realm.
     */
    static final int LINKS_PER_JVM = 4;

    /** A pool of up to {@link #LINKS_PER_JVM} links a world JVM, by its link's URL. */
    private final Map<String, LinkPool> links = new ConcurrentHashMap<>();
    private final Map<String, byte[]> configs = new ConcurrentHashMap<>();
    private final List<Runnable> listeners = new java.util.concurrent.CopyOnWriteArrayList<>();
    /** The address the ports listen on. */
    private volatile java.net.InetAddress address = java.net.InetAddress.getLoopbackAddress();

    /** @param session the website session's token, null while signed out */
    Tunnel(SiteApi api, Supplier<String> session, MachineToken token, Characters characters, Consumer<String> log) {
        this(api, session, token, characters, log, linkOptions());
    }

    /**
     * The links' options: plaintext and certificates as bot-link takes them, zstd offered unless on this machine. A
     * client's frames go on the link as they are read, with no linger for a batch, so they reach the world when a direct
     * connection's would. A THROTTLED open is the login's answer at once, its family's code for too many logins, as the
     * world's own port answers it and closes (LoginPacketHandler.java:198-205), never waited out for the client.
     */
    static BotLink.Options linkOptions() {
        return BotLink.Options.defaults("fastrsc-launcher/" + Main.VERSION).lingerMs(0).waitOutThrottled(false);
    }

    /** @param linkOptions the links' options, a test's (a local server's certificate trusted) */
    Tunnel(SiteApi api, Supplier<String> session, MachineToken token, Characters characters, Consumer<String> log,
            BotLink.Options linkOptions) {
        this.linkOptions = linkOptions.log(log);
        this.api = api;
        this.session = session;
        this.token = token;
        this.characters = characters;
        this.log = log;
    }

    /** The ports {@link #listen} binds from now on on {@code address} in place of 127.0.0.1. */
    Tunnel listenOn(java.net.InetAddress address) {
        this.address = address;
        return this;
    }

    /** {@code r} runs after each poll that read the website. */
    void onChange(Runnable r) {
        listeners.add(r);
    }

    /**
     * The website read again: the realms, the worlds and, signed in, the user's characters, each given a file in each realm
     * it is in if it has none there. Throws when the website cannot be read; what it said last stands.
     */
    void refresh() throws IOException {
        List<SiteApi.Realm> realms = directory.realms().isEmpty() ? api.realms() : directory.realms();
        List<SiteApi.World> worlds = api.worlds();
        String s = session.get();
        SiteApi.Me me = s == null ? null : api.me(s);
        Directory d = new Directory(realms, worlds, me);
        directory = d;
        if (me != null) {
            for (String realm : d.realmKeys()) {
                characters.ensure(realm, d.characterNames(realm));
            }
        }
        publish();
        listeners.forEach(Runnable::run);
    }

    /** Signed out: the user's characters forgotten, every link closed. */
    void signedOut() {
        directory = new Directory(directory.realms(), directory.worlds(), null);
        closeLinks();
        listeners.forEach(Runnable::run);
    }

    /**
     * The default port of each realm: from {@link #FIRST_PORT} on, the realms whose worlds take the authentic clients
     * first, then the rest, each in the site's order.
     */
    static Map<String, Integer> defaultPorts(List<SiteApi.Realm> realms) {
        Map<String, Integer> out = new LinkedHashMap<>();
        int next = FIRST_PORT;
        for (boolean authentic : new boolean[] {true, false}) {
            for (SiteApi.Realm r : realms) {
                if (r.authentic() == authentic) {
                    out.put(r.key().toLowerCase(Locale.ROOT), next++);
                }
            }
        }
        return out;
    }

    /**
     * Each realm's port bound as {@code wanted} says, one bound on another port moved; what could not be bound, by realm,
     * with why.
     */
    synchronized Map<String, String> listen(Map<String, Integer> wanted) {
        this.wanted = new LinkedHashMap<>(wanted);
        Map<String, String> failed = new LinkedHashMap<>();
        for (Map.Entry<String, Integer> e : wanted.entrySet()) {
            LocalPort was = ports.get(e.getKey());
            if (was != null && was.port() == e.getValue()) {
                continue;
            }
            if (was != null) {
                was.close();
                ports.remove(e.getKey());
            }
            try {
                ports.put(e.getKey(), LocalPort.open(address, e.getValue(), e.getKey(), this, this));
            } catch (IOException x) {
                failed.put(e.getKey(), x.getMessage());
                log.accept(e.getKey() + "'s port: " + x.getMessage());
            }
        }
        publish();
        return failed;
    }

    /** The ports last asked of {@link #listen}, by realm; null before the first. */
    private Map<String, Integer> wanted;
    /** Whether {@link Places#LAUNCHER_FILE} says this launcher holds ports: its {@link #close} then says it holds none. */
    private boolean published;

    /**
     * The launcher's files in {@code ~/FastRSC} rewritten where they differ ({@link FolderFiles}): the readme, and {@link
     * Places#LAUNCHER_FILE}'s values, each realm's port and whether this launcher holds it. Only by a launcher that holds
     * a port, so one that bound none (another holds them) leaves the files to that one.
     */
    private synchronized void publish() {
        if (wanted == null || ports.isEmpty() && !published) {
            return;
        }
        List<FolderFiles.Realm> realms = new ArrayList<>();
        for (SiteApi.Realm r : directory.realms()) {
            String key = r.key().toLowerCase(Locale.ROOT);
            Integer want = wanted.get(key);
            LocalPort held = ports.get(key);
            if (want != null || held != null) {
                realms.add(new FolderFiles.Realm(key, r.authentic(), held != null ? held.port() : want, held != null));
            }
        }
        java.nio.file.Path folders = characters.folders();
        try {
            if (FolderFiles.writeChanged(folders.resolve(Places.README_FILE), FolderFiles.readme())) {
                log.accept("Wrote " + folders.resolve(Places.README_FILE));
            }
            FolderFiles.writeChanged(folders.resolve(Places.LAUNCHER_FILE), FolderFiles.values(Main.VERSION, folders,
                    token.file(), rsa, realms).getBytes(java.nio.charset.StandardCharsets.UTF_8));
            published = !ports.isEmpty();
        } catch (IOException e) {
            log.accept("The launcher's files in " + folders + " could not be written: " + e.getMessage());
        }
    }

    /** The port realm {@code realm} is on now; 0 for none. */
    int port(String realm) {
        LocalPort p = ports.get(realm.toLowerCase(Locale.ROOT));
        return p == null ? 0 : p.port();
    }

    MachineToken machineToken() {
        return token;
    }

    @Override
    public boolean tokenMatches(String offered) {
        return token.matches(offered);
    }

    @Override
    public Directory directory() {
        return directory;
    }

    @Override
    public Characters characters() {
        return characters;
    }

    @Override
    public RsaKeys rsa() {
        return rsa;
    }

    @Override
    public void log(String line) {
        log.accept(line);
    }

    @Override
    public void worldSet() {
        listeners.forEach(Runnable::run);
    }

    @Override
    public byte[] configs(String realm) throws IOException {
        byte[] c = configs.get(realm);
        if (c != null) {
            return c;
        }
        Directory d = directory;
        for (LinkPool l : links.values()) {
            if (l.links() > 0 && realm.equalsIgnoreCase(l.welcome().realm())) {
                return keep(realm, l.welcome().configs());
            }
        }
        Directory.World w = d.defaultWorld(realm);
        if (w == null) {
            throw new IOException("no world of " + realm + " is known");
        }
        return keep(realm, pool(w.link()).welcome().configs());
    }

    private byte[] keep(String realm, byte[] frame) {
        byte[] mine = ChannelFrames.withKey(frame, rsa.exponent(), rsa.modulus());
        configs.put(realm, mine);
        return mine;
    }

    @Override
    public GameSession.Carried open(String address, BotLink.OpenRequest r, Channel.Receiver receiver,
            LinkPool.Managed.Listener listener) throws IOException {
        LinkPool.Managed[] managed = new LinkPool.Managed[1];
        java.util.concurrent.atomic.AtomicBoolean ended = new java.util.concurrent.atomic.AtomicBoolean();
        LinkPool.Managed m = pool(address).openManaged(r, receiver, new LinkPool.Managed.Listener() {
            @Override
            public void lost() {
                Channel was = managed[0] == null ? null : managed[0].current();
                Throwable cause = was == null ? null : was.link().lost().getNow(null);
                if (cause instanceof BotLink.LinkError e && e.code() == ERROR_STOPPING) {
                    // The world's JVM stopped, its players with it: the client's connection ends now, as the world's own
                    // socket would close, rather than wait out the reopens on a world that is gone.
                    managed[0].close();
                    ended(Channel.End.LINK_LOST, e);
                    return;
                }
                listener.lost();
            }

            @Override
            public void reattached(Channel c) {
                listener.reattached(c);
            }

            @Override
            public void ended(Channel.End why, IOException error) {
                if (ended.compareAndSet(false, true)) {
                    listener.ended(why, error);
                }
            }
        });
        managed[0] = m;
        Channel c = m.current();
        int code = c == null ? 0 : c.code();
        return new GameSession.Carried() {
            @Override
            public int code() {
                return code;
            }

            @Override
            public void send(byte[] b, int off, int n) {
                m.send(b, off, n);
            }

            @Override
            public void close() {
                m.close();
            }
        };
    }

    /**
     * The pool of the world JVM whose link is {@code address}, the website's {@code link}: links signed in with the
     * session, connected when needed, which every world naming that link shares; a second opened only when the first's
     * channels are taken, up to {@link #LINKS_PER_JVM}.
     */
    LinkPool pool(String address) throws IOException {
        synchronized (links) {
            LinkPool p = links.get(address);
            if (p != null) {
                return p;
            }
            String s = session.get();
            if (s == null) {
                throw new IOException("not signed in");
            }
            p = new LinkPool(URI.create(address), s, linkOptions, LINKS_PER_JVM);
            links.put(address, p);
            return p;
        }
    }

    /**
     * The launcher's login key pair, published (in its jar and in fastrsc's repository): the login it decrypts crossed
     * this machine's loopback alone, so the key keeps nothing secret, and every client that reads its key from the
     * configs takes this one from the launcher's.
     */
    static RsaKeys launcherKeys() {
        try {
            KeyFactory f = KeyFactory.getInstance("RSA");
            RSAPrivateKey priv = (RSAPrivateKey) f.generatePrivate(new PKCS8EncodedKeySpec(pem("login-rsa.pem")));
            RSAPublicKey pub = (RSAPublicKey) f.generatePublic(new X509EncodedKeySpec(pem("login-rsa.pub.pem")));
            return new RsaKeys(pub, priv);
        } catch (GeneralSecurityException | IOException e) {
            throw new IllegalStateException("the launcher's login key cannot be read", e);
        }
    }

    private static byte[] pem(String name) throws IOException {
        try (InputStream in = Tunnel.class.getResourceAsStream(name)) {
            if (in == null) {
                throw new IOException(name + " is not in the launcher");
            }
            String text = new String(in.readAllBytes(), StandardCharsets.US_ASCII);
            return Base64.getMimeDecoder().decode(text.replaceAll("-----[A-Z ]+-----", "").strip());
        }
    }

    /** The realms' ports bound now, by realm. */
    Map<String, Integer> ports() {
        Map<String, Integer> out = new LinkedHashMap<>();
        for (LocalPort p : new ArrayList<>(ports.values())) {
            out.put(p.realm(), p.port());
        }
        return out;
    }

    /** The game connections open on the realms' ports now: each is cut when this launcher ends. */
    int games() {
        int n = 0;
        for (LocalPort p : new ArrayList<>(ports.values())) {
            n += p.games();
        }
        return n;
    }

    @Override
    public synchronized void close() {
        ports.values().forEach(LocalPort::close);
        ports.clear();
        publish();
        closeLinks();
    }

    /** Every link closed, each channel's CLOSE sent as its client's leaving would send it. */
    private void closeLinks() {
        List<LinkPool> all;
        synchronized (links) {
            all = new ArrayList<>(links.values());
            links.clear();
        }
        all.forEach(LinkPool::close);
    }
}
