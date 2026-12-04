package fastrsc.launcher;

import fastrsc.server.login.RsaKeys;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.math.BigInteger;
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
    /** A pool of one link a world JVM, by its address. */
    private final Map<String, LinkPool> links = new ConcurrentHashMap<>();
    private final Map<String, byte[]> configs = new ConcurrentHashMap<>();
    private final List<Runnable> listeners = new java.util.concurrent.CopyOnWriteArrayList<>();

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

    /** {@code r} runs after each poll that read the website. */
    void onChange(Runnable r) {
        listeners.add(r);
    }

    /**
     * The website read again: the realms, the worlds and, signed in, the user's characters, each given a file if it has
     * none. Throws when the website cannot be read; what it said last stands.
     */
    void refresh() throws IOException {
        List<SiteApi.Realm> realms = directory.realms().isEmpty() ? api.realms() : directory.realms();
        List<SiteApi.World> worlds = api.worlds();
        String s = session.get();
        SiteApi.Me me = s == null ? null : api.me(s);
        Directory d = new Directory(realms, worlds, me);
        directory = d;
        if (me != null) {
            characters.ensure(d.characterNames(), d.realmKeys());
        }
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
                ports.put(e.getKey(), LocalPort.open(e.getValue(), e.getKey(), this, this));
                log.accept(e.getKey() + " on 127.0.0.1:" + e.getValue());
            } catch (IOException x) {
                failed.put(e.getKey(), x.getMessage());
                log.accept(e.getKey() + "'s port: " + x.getMessage());
            }
        }
        return failed;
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
        byte[] mine = withKey(frame, rsa.exponent(), rsa.modulus());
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

    /** The pool of the world JVM at {@code address}: one link, signed in with the session, connected when needed. */
    private LinkPool pool(String address) throws IOException {
        synchronized (links) {
            LinkPool p = links.get(address);
            if (p != null) {
                return p;
            }
            String s = session.get();
            if (s == null) {
                throw new IOException("not signed in");
            }
            p = new LinkPool(URI.create(address), s, linkOptions, 1);
            links.put(address, p);
            return p;
        }
    }

    /**
     * The custom configs frame (a u16 length counting itself, opcode 19, the body; ServerConfigs) with the RSA key it
     * ends with, the exponent and the modulus as decimal lines before the last two settings, made {@code e} and
     * {@code n}.
     */
    static byte[] withKey(byte[] frame, BigInteger e, BigInteger n) {
        int end = frame.length - 2;
        if (end < 4 || frame[end - 1] != '\n') {
            throw new IllegalArgumentException("not a configs frame");
        }
        int modulusStart = digitsBack(frame, end - 1);
        if (modulusStart < 1 || frame[modulusStart - 1] != '\n') {
            throw new IllegalArgumentException("a configs frame with no modulus");
        }
        int exponentStart = digitsBack(frame, modulusStart - 1);
        ByteArrayOutputStream b = new ByteArrayOutputStream(frame.length + 64);
        b.write(frame, 0, exponentStart);
        b.writeBytes((e + "\n" + n + "\n").getBytes(StandardCharsets.US_ASCII));
        b.write(frame, end, 2);
        byte[] out = b.toByteArray();
        out[0] = (byte) (out.length >> 8);
        out[1] = (byte) out.length;
        return out;
    }

    /** Where the decimal digits ending just before {@code end} start. */
    private static int digitsBack(byte[] b, int end) {
        int i = end;
        while (i > 3 && b[i - 1] >= '0' && b[i - 1] <= '9') {
            i--;
        }
        if (i == end) {
            throw new IllegalArgumentException("a configs frame with no key");
        }
        return i;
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

    @Override
    public void close() {
        ports.values().forEach(LocalPort::close);
        ports.clear();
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
