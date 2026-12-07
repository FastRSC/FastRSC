package fastrsc.web;

import fastrsc.backbone.DeploymentConfig;
import fastrsc.backbone.Worlds;
import fastrsc.backbone.admin.Operator;
import fastrsc.backbone.testing.LiveRoot;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.backbone.Database;
import fastrsc.web.map.MapService;
import fastrsc.web.map.MapSettings;
import java.io.Reader;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.concurrent.CountDownLatch;
import openrsc.mapbake.BakedTree;

/**
 * A local deployment for a look at the launcher by hand (docs/launcher.md §14): a scratch database, one real world of a
 * realm ({@code kimchi} on {@code rsccoleslaw.conf}, its conf, unless given) on a data root, its game port on TCP and its feed, and
 * the website with the launcher's sign-in on, and {@code <dir>/downloads} served at {@code http://127.0.0.1:<release>/},
 * standing in for the GitHub release (put a release there with {@code ReleaseTool publish}; the launcher's {@code
 * --release}). The player {@code Wren} and {@code Otto}, a second user's character, are made; Wren signs in with a Discord
 * in the host's own process ({@link FakeProvider}), whose authorization page grants as them. {@code --ws} is the JVM's
 * WebSocket endpoint's port ({@code fastrsc_websocket_port}), named {@code local-1}: the launcher's and the browser
 * client's links are on {@code /ws/local-1} there, which the website names as every world's link (docs/launcher-tunnel.md
 * §6); with {@code --cert} and {@code --key}, the port's PEM certificate and PKCS#8 key, the link is {@code wss://}, for a
 * launcher that trusts the port's certificate (fastrsc-cli with it in {@code SSL_CERT_FILE}), and {@code ws://} without. With
 * {@code --worlds n}, worlds 1 to n of the realm on one JVM, their game and feed ports counted up from {@code --game} and
 * {@code --feed}, all on the one endpoint. With {@code --bot}, the worlds take links on that TCP port too, for a bot
 * pointed at it. {@code --overrides} adds conf overrides to every world's, as {@code enforce_custom_client_version=false,
 * client_version=10009} for IdleRSC. {@code --link} names another origin the website gives for the endpoint, a proxy's in
 * front of the port ({@code ws://host:port}), to drop a link under a launcher. With {@code --play}, the browser client's
 * built site ({@code :clients:browser:site}), the website plays the worlds in the browser at {@code /play/web}, over the
 * same links. Runs until stopped.
 *
 * <pre>
 * java --enable-native-access=ALL-UNNAMED -cp "$(cat web/build/e2e/classpath.txt)" fastrsc.web.LauncherLocalHost
 *     --dir &lt;dir&gt; --data-root &lt;a data root&gt; --ws 43590 [--cert &lt;cert.pem&gt; --key &lt;key.pem&gt;] [--realm kimchi]
 *     [--conf rsccoleslaw.conf] [--listen 43620] [--game 43591] [--feed 48399] [--release 43621] [--worlds 1] [--bot 43599]
 *     [--link &lt;origin&gt;] [--overrides "k=v, k=v"] [--play &lt;the client's site&gt;]
 * </pre>
 */
final class LauncherLocalHost {

    static final String PLAYER = "Wren";
    static final String OTHER = "Otto";

    private LauncherLocalHost() {}

    public static void main(String[] args) throws Exception {
        Map<String, String> o = new LinkedHashMap<>();
        for (int i = 0; i + 1 < args.length; i += 2) {
            o.put(args[i], args[i + 1]);
        }
        Path dir = Files.createDirectories(Path.of(o.get("--dir")).toAbsolutePath());
        Path root = LiveRoot.of(Path.of(o.get("--data-root")).toAbsolutePath());
        int listen = Integer.parseInt(o.getOrDefault("--listen", "43620"));
        int game = Integer.parseInt(o.getOrDefault("--game", "43591"));
        int feed = Integer.parseInt(o.getOrDefault("--feed", "48399"));
        int releasePort = Integer.parseInt(o.getOrDefault("--release", "43621"));
        String realm = o.getOrDefault("--realm", "kimchi");
        String conf = o.getOrDefault("--conf", "rsccoleslaw.conf");
        int ws = Integer.parseInt(java.util.Objects.requireNonNull(o.get("--ws"), "--ws, the JVM's WebSocket endpoint's port"));
        int count = Integer.parseInt(o.getOrDefault("--worlds", "1"));
        String bot = o.get("--bot");
        boolean tls = o.containsKey("--cert");
        String extra = o.containsKey("--overrides") ? ", " + o.get("--overrides") : "";
        String links = ", fastrsc_websocket=true, upstream_websocket=false, fastrsc_websocket_port=" + ws
                + ", fastrsc_websocket_name=local-1"
                + (tls ? ", ssl_server_cert_path=" + Path.of(o.get("--cert")).toAbsolutePath()
                        + ", ssl_server_key_path=" + Path.of(o.get("--key")).toAbsolutePath() : "")
                + (bot == null ? "" : ", bot_transport_port=" + Integer.parseInt(bot));
        String origin = o.getOrDefault("--link", (tls ? "wss" : "ws") + "://127.0.0.1:" + ws);

        Database.Config db = TestPostgres.scratch("launcher local");
        Files.writeString(dir.resolve("feed-token"), "t".repeat(40) + "\n");
        Files.createDirectories(dir.resolve("logs"));
        Path downloads = Files.createDirectories(dir.resolve("downloads"));
        List<String> lines = new ArrayList<>(List.of(
                "database.user = " + TestPostgres.USER,
                "database.pool = 4",
                "bus = postgres",
                "realms = " + realm));
        StringBuilder feeds = new StringBuilder();
        for (int n = 1; n <= count; n++) {
            lines.add("world." + n + ".name = " + n);
            lines.add("world." + n + ".realm = " + realm);
            lines.add("world." + n + ".data_root = " + root);
            lines.add("world." + n + ".conf = " + conf);
            lines.add("world." + n + ".overrides = server_port=" + (game + n - 1) + ", world_feed=" + (feed + n - 1)
                    + ", world_feed_token_file=" + dir.resolve("feed-token") + ", stop_countdown_seconds=0" + links + extra);
            lines.add("world." + n + ".log_dir = " + Files.createDirectories(dir.resolve("logs").resolve("w" + n)));
            feeds.append(n == 1 ? "" : ", ").append(n).append("=127.0.0.1:").append(feed + n - 1);
        }
        lines.add("admin.scratch = scratch");
        lines.add("");
        String deployment = String.join("\n", lines);
        Path deploymentFile = dir.resolve("deployment.properties");
        Files.writeString(deploymentFile, "database.url = " + db.url() + "\n" + deployment);
        Properties p = new Properties();
        try (Reader r = Files.newBufferedReader(deploymentFile)) {
            p.load(r);
        }
        Worlds worlds = Worlds.boot(DeploymentConfig.of(p, dir));
        Operator operator = Operator.open(deploymentFile, Files.createDirectories(dir.resolve("operator-scratch")));
        operator.accounts().create(PLAYER, WebFixture.PASSWORD, "0.0.0.0");
        operator.accounts().create(OTHER, WebFixture.PASSWORD, "0.0.0.0");
        FakeProvider provider = new FakeProvider();
        Files.writeString(dir.resolve("discord-secret"), FakeProvider.SECRET + "\n");
        long player = java.util.Objects.requireNonNull(operator.accounts().users().resolve("account:" + PLAYER));
        operator.accounts().users().link(null, player, "discord", "launcher-" + PLAYER.toLowerCase(java.util.Locale.ROOT), false);
        provider.offer(PLAYER, "launcher-" + PLAYER.toLowerCase(java.util.Locale.ROOT));
        List<String> site = new ArrayList<>(provider.settings("discord-secret"));
        site.replaceAll(l -> l.startsWith("site.public_url") ? "site.public_url = http://127.0.0.1:" + listen : l);

        Path bake = dir.resolve("bake");
        WebFixture.bake(bake, realm);
        List<String> play = new ArrayList<>();
        if (o.containsKey("--play")) {
            play.add("map.play_client = " + Path.of(o.get("--play")).toAbsolutePath());
        }
        Path webProperties = dir.resolve("web.properties");
        Files.writeString(webProperties, String.join("\n",
                "database.url = " + db.url(),
                deployment,
                "map.listen = 127.0.0.1:" + listen,
                "map.feed_token_file = feed-token",
                "map.bake_dir = bake",
                "map.worlds = " + feeds,
                "map.session_cookie = " + WebFixture.COOKIE,
                "site.launcher = true",
                "map.link_origin = " + origin,
                String.join("\n", play),
                String.join("\n", site),
                ""));
        WebSettings s = WebSettings.load(webProperties);
        List<MapService.RealmData> realms = new ArrayList<>();
        for (MapSettings.Realm r : s.map().realms()) {
            realms.add(new MapService.RealmData(r, BakedTree.open(r.bakeDir())));
        }
        WebMain web = WebMain.start(s, realms, List.of());
        com.sun.net.httpserver.HttpServer release = serve(downloads, releasePort);

        CountDownLatch stopped = new CountDownLatch(1);
        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            release.stop(0);
            for (AutoCloseable c : List.<AutoCloseable>of(web, operator, worlds, provider)) {
                try {
                    c.close();
                } catch (Exception e) {
                    System.err.println("launcher host: closing " + c + ": " + e);
                }
            }
            stopped.countDown();
        }));
        System.out.println("launcher host ready: the website http://127.0.0.1:" + listen + ", worlds 1 to " + count + " from 127.0.0.1:"
                + game + ", their link " + origin + "/ws/local-1" + (bot == null ? "" : " and tcp://127.0.0.1:" + bot)
                + "; player " + PLAYER + ", signed in with Discord at " + provider.base() + "; release into " + downloads
                + ", served at http://127.0.0.1:" + releasePort + "/");
        stopped.await();
    }

    /** The files of {@code dir}, each by its plain name, at {@code http://127.0.0.1:<port>/<name>}. */
    private static com.sun.net.httpserver.HttpServer serve(Path dir, int port) throws java.io.IOException {
        var server = com.sun.net.httpserver.HttpServer.create(new java.net.InetSocketAddress("127.0.0.1", port), 0);
        server.createContext("/", x -> {
            try (x) {
                String name = x.getRequestURI().getPath().substring(1);
                Path f = dir.resolve(name);
                if (!x.getRequestMethod().equals("GET") || !name.matches("[A-Za-z0-9][A-Za-z0-9._+-]*") || !Files.isRegularFile(f)) {
                    x.sendResponseHeaders(404, -1);
                    return;
                }
                x.sendResponseHeaders(200, Files.size(f));
                try (var out = x.getResponseBody()) {
                    Files.copy(f, out);
                }
            }
        });
        server.start();
        return server;
    }
}
