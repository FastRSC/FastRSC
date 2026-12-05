package fastrsc.web.map;

import java.io.IOException;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.URI;
import java.net.URISyntaxException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Properties;
import java.util.regex.Pattern;
import openrsc.mapbake.BakedTree;
import org.jspecify.annotations.Nullable;

/**
 * The map service's settings, the website's {@code map.} keys ({@code fastrsc.web.WebSettings}): where it listens, and
 * the realms it maps (each one's bake, made ahead of time by the map's bake tool, {@code openrsc.mapbake.MapBakeMain},
 * and each of its worlds' feed). The website logs its viewers in itself ({@link StaffLogins}).
 *
 * <pre>
 * listen = 127.0.0.1:43620                         (default)
 * bake_dir = /var/lib/fastrsc-map/radium            (required: the realm's bake)
 * name = Radium                                    (default: the realm's key)
 * feed_token_file = /etc/fastrsc/world-feed-token   (required)
 * worlds = 1=127.0.0.1:44001, 2=127.0.0.1:44002    (required: each world's number and feed address)
 * cookie_secure = auto                             (default: Secure for a request that came over https; or true, false)
 * client_address_header = CF-Connecting-IP X-Forwarded-For  (default none: the connection's own address; tried in order)
 * trusted_proxies = 127.0.0.1, ::1                  (default; addresses and CIDR blocks whose headers are believed)
 * public_clients_only = true                       (default false: a request naming no public client makes no user and
 *                                                   no character, and its address is recorded as 0.0.0.0)
 * play_client = /opt/fastrsc-map/client             (default none: the browser game client's built folder)
 * link_origin = wss://fastrsc.example.org          (default none: where the worlds' JVM endpoints are reached, each
 *                                                   world's link {@code <origin>/ws/<the JVM's name>}; required with
 *                                                   play_client and with the website's launcher routes)
 * public_ids_file = /var/lib/fastrsc-map/ids.json  (default none: where a stopping service leaves its public ids)
 * session_cookie = worldmap_session                (default: the session cookie's name)
 * session_cookie_former = old_session              (default none: names it had before, still read, then dropped)
 * </pre>
 *
 * That is one realm, keyed by its bake's key. Several are {@code realms = <key>, <key>, …}, in the order the world
 * picker lists them, each with {@code realm.<key>.bake_dir} and {@code .worlds} of its own and
 * {@code realm.<key>.name} and {@code .feed_token_file} defaulting to the keys above; then {@code bake_dir},
 * {@code worlds} and {@code name} are not set outside a realm. A key is lowercase letters, digits and {@code -}. Paths
 * are relative to the settings file's folder unless said otherwise.
 *
 * <p>What a bake is made from, {@code data_root}, {@code realm_conf} (a realm's {@code conf}) and {@code client_cache},
 * shared or a realm's own, is the bake tool's to read: the service names it in the bake a missing or stale bake needs
 * ({@link Realm#bake}), and draws the realm's 3D card from it ({@code RealmCard3d}).
 *
 * @param realms in the order the world picker lists them, at least one, no world in two
 * @param play the game client the service serves at {@code /play/web}; null for none
 * @param linkOrigin the {@code ws://} or {@code wss://} origin the worlds' JVM endpoints are reached at ({@link
 *     WorldLinks}); null for none, when no world has a link
 * @param publicIdsFile where a stopping service leaves each login's public id for the next ({@link KeptIds}); null
 *     for none, when a restart gives every login a new one
 */
public record MapSettings(
        InetSocketAddress listen,
        List<Realm> realms,
        CookieSecure secureCookie,
        ClientAddress clientAddress,
        @Nullable Play play,
        @Nullable URI linkOrigin,
        @Nullable Path publicIdsFile,
        SessionCookie sessionCookie) {

    /**
     * The session cookie's name ({@code session_cookie}, {@link StaffAuth#COOKIE} unless set), and the names it had
     * before ({@code session_cookie_former}), which a request is still read by and an answer drops.
     */
    public record SessionCookie(String name, List<String> former) {

        static final Pattern NAME = Pattern.compile("[A-Za-z0-9_-]{1,64}");

        public SessionCookie {
            former = List.copyOf(former);
            for (String n : listOf(name, former)) {
                if (!NAME.matcher(n).matches()) {
                    throw new IllegalArgumentException("a session cookie's name is letters, digits, _ and -, not " + n);
                }
            }
            if (former.contains(name)) {
                throw new IllegalArgumentException("session_cookie_former names session_cookie, " + name);
            }
        }

        private static List<String> listOf(String name, List<String> former) {
            List<String> all = new ArrayList<>(former);
            all.add(name);
            return all;
        }
    }

    /**
     * When the session cookie is {@code Secure}: always, never, or for a request that came over https, the
     * connection's own or a trusted proxy's {@code X-Forwarded-Proto} (a page served over https, and over plain http on
     * a LAN, logs in on both).
     */
    public enum CookieSecure {
        ALWAYS,
        NEVER,
        AUTO
    }

    /** A world's number and where its feed listens. */
    public record FeedAddress(int world, InetSocketAddress address) {}

    /**
     * A realm the map shows: its bake and its worlds' feeds.
     *
     * @param key the realm's id in the map's URLs
     * @param name what the world picker heads its worlds with
     * @param bake what the settings say the bake is made from, for a bake it lacks
     * @param worlds in the order the world picker lists them
     */
    public record Realm(
            String key, String name, Path bakeDir, BakeInputs bake, String feedToken, List<FeedAddress> worlds) {

        public Realm {
            worlds = List.copyOf(worlds);
        }
    }

    /** What a realm's bake is made from, as far as the settings say: each null where they do not. */
    public record BakeInputs(
            @Nullable Path dataRoot,
            @Nullable Path realmConf,
            @Nullable Path clientCache) {

        /** The bake tool's command that bakes {@code bakeDir} from these, a placeholder for each one unknown. */
        public String command(Path bakeDir) {
            return "java -jar map-bake.jar --out " + bakeDir
                    + " --data-root " + (dataRoot != null ? dataRoot : "<the realm's data root>")
                    + " --conf " + (realmConf != null ? realmConf : "<the realm's conf>")
                    + " --client-cache " + (clientCache != null ? clientCache : "<the client's Cache folder>");
        }
    }

    /**
     * The browser game client, which plays each world over the link of the JVM serving it ({@link WorldLinks}).
     *
     * @param client the client's built folder: its {@code teavm/classes.js} and baked {@code cache/} and {@code pack/}
     */
    public record Play(Path client) {}

    /** The shortest token or secret either file may hold, as fastrsc requires of both. */
    static final int MIN_SECRET = 32;

    public MapSettings {
        realms = List.copyOf(realms);
    }

    /** Every realm's worlds, realm by realm. */
    public List<FeedAddress> worlds() {
        List<FeedAddress> out = new ArrayList<>();
        for (Realm r : realms) {
            out.addAll(r.worlds());
        }
        return out;
    }

    /**
     * The settings in {@code p}, its paths relative to {@code base}; other keys are left to the host.
     *
     * @throws IllegalArgumentException naming the key, for a setting missing or unreadable
     */
    public static MapSettings of(Properties p, Path base) throws IOException {
        List<Realm> realms = realms(p, base);
        if (!p.getProperty("play_addresses", "").isBlank()) {
            throw new IllegalArgumentException("play_addresses is gone: each world's link is its JVM's endpoint, which the world"
                    + " publishes; set link_origin, the origin those endpoints are reached at");
        }
        return new MapSettings(
                address(p.getProperty("listen", "127.0.0.1:43620").trim(), "listen"),
                realms,
                cookieSecure(p.getProperty("cookie_secure", "auto").trim()),
                ClientAddress.parse(
                        p.getProperty("client_address_header", "").trim(),
                        p.getProperty("trusted_proxies", "127.0.0.1, ::1"),
                        flag(p.getProperty("public_clients_only", "false").trim(), "public_clients_only")),
                play(p, base),
                linkOrigin(p),
                optionalPath(p, base, "public_ids_file"),
                new SessionCookie(
                        p.getProperty("session_cookie", StaffAuth.COOKIE).trim(),
                        java.util.Arrays.stream(p.getProperty("session_cookie_former", "")
                                        .split(","))
                                .map(String::trim)
                                .filter(v -> !v.isEmpty())
                                .toList()));
    }

    private static boolean flag(String v, String key) {
        return switch (v.toLowerCase(Locale.ROOT)) {
            case "true" -> true;
            case "false" -> false;
            default -> throw new IllegalArgumentException(key + " is true or false, not " + v);
        };
    }

    private static CookieSecure cookieSecure(String v) {
        return switch (v.toLowerCase(Locale.ROOT)) {
            case "true" -> CookieSecure.ALWAYS;
            case "false" -> CookieSecure.NEVER;
            case "auto" -> CookieSecure.AUTO;
            default -> throw new IllegalArgumentException("cookie_secure is true, false or auto, not " + v);
        };
    }

    private static @Nullable Path optionalPath(Properties p, Path base, String key) {
        String v = p.getProperty(key, "").trim();
        return v.isEmpty() ? null : base.resolve(v);
    }

    /** The keys a realm of several sets for itself alone. */
    private static final List<String> REALM_OWN = List.of("realm_conf", "bake_dir", "worlds", "name");

    private static final Pattern KEY = Pattern.compile("[a-z0-9][a-z0-9-]*");

    private static List<Realm> realms(Properties p, Path base) throws IOException {
        String listed = p.getProperty("realms", "").trim();
        List<Realm> out = new ArrayList<>();
        if (listed.isEmpty()) {
            String conf = p.getProperty("realm_conf", "").trim();
            String key = conf.isEmpty() ? bakedKey(base.resolve(required(p, "bake_dir"))) : keyOf(Path.of(conf));
            out.add(realm(p, base, KEY.matcher(key).matches() ? key : "realm", ""));
        } else {
            for (String own : REALM_OWN) {
                if (!p.getProperty(own, "").isBlank()) {
                    throw new IllegalArgumentException(own + " is set per realm (realm.<key>." + own + ") with realms");
                }
            }
            for (String part : listed.split(",", -1)) {
                String key = part.trim();
                if (!KEY.matcher(key).matches()) {
                    throw new IllegalArgumentException(
                            "realms lists keys of lowercase letters, digits and -, not " + key);
                }
                for (Realm r : out) {
                    if (r.key().equals(key)) {
                        throw new IllegalArgumentException("realms lists " + key + " twice");
                    }
                }
                out.add(realm(p, base, key, "realm." + key + "."));
            }
        }
        Map<Integer, String> worldRealm = new LinkedHashMap<>();
        Map<Path, String> bakes = new LinkedHashMap<>();
        for (Realm r : out) {
            for (FeedAddress a : r.worlds()) {
                String was = worldRealm.put(a.world(), r.key());
                if (was != null) {
                    throw new IllegalArgumentException(
                            "world " + a.world() + " is " + was + "'s and " + r.key() + "'s");
                }
            }
            String was = bakes.put(r.bakeDir().normalize(), r.key());
            if (was != null) {
                throw new IllegalArgumentException(was + " and " + r.key() + " are baked into the same bake_dir");
            }
        }
        return out;
    }

    /** The realm {@code key}, its own settings under {@code prefix} and the shared ones without it. */
    private static Realm realm(Properties p, Path base, String key, String prefix) throws IOException {
        String name = p.getProperty(prefix + "name", "").trim();
        return new Realm(
                key,
                name.isEmpty() ? key : name,
                base.resolve(required(p, prefix + "bake_dir")),
                bakeInputs(p, base, prefix),
                secret(p, base, orShared(p, prefix, "feed_token_file")),
                worlds(required(p, prefix + "worlds"), prefix + "worlds"));
    }

    private static BakeInputs bakeInputs(Properties p, Path base, String prefix) {
        String root = p.getProperty(orShared(p, prefix, "data_root"), "").trim();
        String conf = p.getProperty(prefix.isEmpty() ? "realm_conf" : prefix + "conf", "")
                .trim();
        String cache = p.getProperty(orShared(p, prefix, "client_cache"), "").trim();
        Path dataRoot = root.isEmpty() ? null : base.resolve(root);
        return new BakeInputs(
                dataRoot,
                conf.isEmpty() ? null : dataRoot != null ? dataRoot.resolve(conf) : base.resolve(conf),
                cache.isEmpty() ? null : base.resolve(cache));
    }

    /** The key a realm conf's file name makes. */
    private static String keyOf(Path conf) {
        return conf.getFileName()
                .toString()
                .replaceFirst("\\.conf$", "")
                .toLowerCase(Locale.ROOT)
                .replaceAll("[^a-z0-9-]", "-");
    }

    /** The key the bake in {@code bakeDir} was baked under; {@code realm} for none. */
    private static String bakedKey(Path bakeDir) {
        BakedTree.Info info = BakedTree.info(bakeDir);
        return info == null ? "realm" : info.key();
    }

    /** The property that holds {@code key} for the realm under {@code prefix}: its own when set, else the shared one. */
    private static String orShared(Properties p, String prefix, String key) {
        return !prefix.isEmpty() && !p.getProperty(prefix + key, "").isBlank() ? prefix + key : key;
    }

    private static @Nullable Play play(Properties p, Path base) {
        String client = p.getProperty("play_client", "").trim();
        if (client.isEmpty()) {
            return null;
        }
        if (p.getProperty("link_origin", "").isBlank()) {
            throw new IllegalArgumentException("play_client needs link_origin, where the worlds' JVM endpoints are reached");
        }
        Path dir = base.resolve(client);
        if (!Files.isRegularFile(dir.resolve("teavm/classes.js"))) {
            throw new IllegalArgumentException("play_client " + dir + " holds no teavm/classes.js");
        }
        return new Play(dir);
    }

    /** {@code link_origin}: a {@code ws://} or {@code wss://} origin, a host and maybe a port, no path; null unset. */
    static @Nullable URI linkOrigin(Properties p) {
        String v = p.getProperty("link_origin", "").trim();
        if (v.isEmpty()) {
            return null;
        }
        URI u;
        try {
            u = new URI(v);
        } catch (URISyntaxException e) {
            throw new IllegalArgumentException("link_origin is ws://host[:port] or wss://host[:port], not " + v, e);
        }
        String path = u.getRawPath();
        if (!("ws".equals(u.getScheme()) || "wss".equals(u.getScheme())) || u.getHost() == null || u.getRawUserInfo() != null
                || path != null && !path.isEmpty() && !path.equals("/") || u.getRawQuery() != null || u.getRawFragment() != null) {
            throw new IllegalArgumentException("link_origin is ws://host[:port] or wss://host[:port], not " + v);
        }
        return URI.create(u.getScheme() + "://" + u.getRawAuthority());
    }

    private static String required(Properties p, String key) {
        String v = p.getProperty(key, "").trim();
        if (v.isEmpty()) {
            throw new IllegalArgumentException(key + " is required");
        }
        return v;
    }

    /** The first line of the file {@code key} names, of {@link #MIN_SECRET} characters or more. */
    private static String secret(Properties p, Path base, String key) throws IOException {
        Path f = base.resolve(required(p, key));
        if (!Files.isReadable(f)) {
            throw new IllegalArgumentException(key + " " + f + " cannot be read");
        }
        String s = Files.readString(f).lines().findFirst().orElse("").strip();
        if (s.length() < MIN_SECRET) {
            throw new IllegalArgumentException(
                    key + " " + f + " holds " + s.length() + " characters, under " + MIN_SECRET);
        }
        return s;
    }

    static List<FeedAddress> worlds(String spec) {
        return worlds(spec, "worlds");
    }

    private static List<FeedAddress> worlds(String spec, String key) {
        List<FeedAddress> out = new ArrayList<>();
        for (String part : spec.split(",")) {
            String s = part.trim();
            int eq = s.indexOf('=');
            if (eq <= 0) {
                throw new IllegalArgumentException(key + " lists <world>=<host>:<port>, not " + s);
            }
            int world;
            try {
                world = Integer.parseInt(s.substring(0, eq).trim());
            } catch (NumberFormatException e) {
                throw new IllegalArgumentException(key + " lists <world>=<host>:<port>, not " + s);
            }
            for (FeedAddress a : out) {
                if (a.world() == world) {
                    throw new IllegalArgumentException(key + " lists world " + world + " twice");
                }
            }
            out.add(new FeedAddress(world, address(s.substring(eq + 1).trim(), key)));
        }
        return out;
    }

    private static InetSocketAddress address(String hostPort, String key) {
        int colon = hostPort.lastIndexOf(':');
        if (colon <= 0) {
            throw new IllegalArgumentException(key + " takes <host>:<port>, not " + hostPort);
        }
        try {
            String host = hostPort.substring(0, colon);
            if (host.startsWith("[") && host.endsWith("]")) {
                host = host.substring(1, host.length() - 1);
            }
            return new InetSocketAddress(InetAddress.getByName(host), Integer.parseInt(hostPort.substring(colon + 1)));
        } catch (IOException | NumberFormatException e) {
            throw new IllegalArgumentException(key + " takes <host>:<port>, not " + hostPort, e);
        }
    }
}
