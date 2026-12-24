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
 * and its worlds). The website logs its viewers in itself ({@link StaffLogins}).
 *
 * <pre>
 * listen = 127.0.0.1:43620                         (default)
 * bake_dir = /var/lib/fastrsc-map/radium            (required: the realm's bake)
 * name = Radium                                    (default: the realm's key)
 * worlds = 1, 2                                    (required: the realm's worlds, each read over its JVM's link)
 * cookie_secure = auto                             (default: Secure for a request that came over https; or true, false)
 * client_address_header = CF-Connecting-IP X-Forwarded-For  (default none: the connection's own address; tried in order)
 * trusted_proxies = 127.0.0.1, ::1                  (default; addresses and CIDR blocks whose headers are believed)
 * public_clients_only = true                       (default false: a request naming no public client makes no user and
 *                                                   no character, and its address is recorded as 0.0.0.0)
 * play_client = /opt/fastrsc-map/client             (default none: the browser game client's built folder)
 * link_origin = wss://fastrsc.example.org          (required: where the worlds' endpoints are reached, each
 *                                                   world's link {@code <origin>/ws/<the endpoint's name>})
 * link_ports = false                               (default: a proxy at the origin routes each endpoint's path to
 *                                                   its port; true: each is reached at the origin's host on the
 *                                                   port it listens on, as the world published it)
 * session_cookie = worldmap_session                (default: the session cookie's name)
 * session_cookie_former = old_session              (default none: names it had before, still read, then dropped)
 * </pre>
 *
 * That is one realm, keyed by its bake's key. Several are {@code realms = <key>, <key>, …}, in the order the world
 * picker lists them, each with {@code realm.<key>.bake_dir} and {@code .worlds} of its own and
 * {@code realm.<key>.name} defaulting to the key above; then {@code bake_dir},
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
 *     WorldLinks}), which the map's viewers and the website itself read the worlds over ({@link SiteWorlds})
 * @param linkPorts whether each endpoint is reached at the origin's host on the port the world published for it
 */
public record MapSettings(
        InetSocketAddress listen,
        List<Realm> realms,
        CookieSecure secureCookie,
        ClientAddress clientAddress,
        @Nullable Play play,
        URI linkOrigin,
        boolean linkPorts,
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

    /**
     * A realm the map shows: its bake and its worlds.
     *
     * @param key the realm's id in the map's URLs
     * @param name what the world picker heads its worlds with
     * @param bake what the settings say the bake is made from, for a bake it lacks
     * @param worlds in the order the world picker lists them
     */
    public record Realm(
            String key, String name, Path bakeDir, BakeInputs bake, List<Integer> worlds) {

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

    public MapSettings {
        realms = List.copyOf(realms);
    }

    /** Every realm's worlds, realm by realm. */
    public List<Integer> worlds() {
        List<Integer> out = new ArrayList<>();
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
        for (String gone : List.of("feed_token_file", "public_ids_file")) {
            if (p.stringPropertyNames().stream().anyMatch(k -> k.equals(gone) || k.endsWith("." + gone))) {
                throw new IllegalArgumentException(gone + " is gone: the map reads each world over its JVM's link"
                        + " (link_origin); remove it");
            }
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
                flag(p.getProperty("link_ports", "false").trim(), "link_ports"),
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
            for (int a : r.worlds()) {
                String was = worldRealm.put(a, r.key());
                if (was != null) {
                    throw new IllegalArgumentException(
                            "world " + a + " is " + was + "'s and " + r.key() + "'s");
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
        Path dir = base.resolve(client);
        if (!Files.isRegularFile(dir.resolve("teavm/classes.js"))) {
            throw new IllegalArgumentException("play_client " + dir + " holds no teavm/classes.js");
        }
        return new Play(dir);
    }

    /** {@code link_origin}: a {@code ws://} or {@code wss://} origin, a host and maybe a port, no path. */
    static URI linkOrigin(Properties p) {
        String v = required(p, "link_origin");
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

    static List<Integer> worlds(String spec) {
        return worlds(spec, "worlds");
    }

    private static List<Integer> worlds(String spec, String key) {
        List<Integer> out = new ArrayList<>();
        for (String part : spec.split(",")) {
            String s = part.trim();
            int world;
            try {
                world = Integer.parseInt(s);
            } catch (NumberFormatException e) {
                throw new IllegalArgumentException(key + " lists world numbers, not " + s);
            }
            if (out.contains(world)) {
                throw new IllegalArgumentException(key + " lists world " + world + " twice");
            }
            out.add(world);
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
