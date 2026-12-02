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
 * realm ({@code cabbage} on {@code rsccabbage.conf} unless given) on a data root, its game port on TCP and its feed, and
 * the website with the launcher's sign-in on, its addresses pointing at that world, and {@code <dir>/downloads} served
 * at {@code http://127.0.0.1:<release>/}, standing in for the GitHub release (put a release there with {@code ReleaseTool
 * publish}; the launcher's {@code --release}). The player {@code Wren} has a game password, for the website's password
 * login, which stands in for Discord here. With {@code --ws}, the world also takes WebSocket connections on that port, the
 * launcher's address is {@code ws://127.0.0.1:<port>/}, and {@code --cert} and {@code --key} are the port's PEM certificate
 * and PKCS#8 key (the port takes TLS and plain alike). Runs until stopped.
 *
 * <pre>
 * java --enable-native-access=ALL-UNNAMED -cp "$(cat web/build/e2e/classpath.txt)" fastrsc.web.LauncherLocalHost
 *     --dir &lt;dir&gt; --data-root &lt;a data root&gt; [--realm cabbage] [--conf rsccabbage.conf] [--listen 43620] [--game 43591]
 *     [--feed 48399] [--release 43621] [--ws 43592 --cert &lt;cert.pem&gt; --key &lt;key.pem&gt;]
 * </pre>
 */
final class LauncherLocalHost {

    static final String PLAYER = "Wren";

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
        String realm = o.getOrDefault("--realm", "cabbage");
        String conf = o.getOrDefault("--conf", "rsccabbage.conf");
        String ws = o.get("--ws");
        String webSocket = ws == null ? "" : ", want_feature_websockets=true, ws_server_port=" + Integer.parseInt(ws)
                + ", ssl_server_cert_path=" + Path.of(o.get("--cert")).toAbsolutePath()
                + ", ssl_server_key_path=" + Path.of(o.get("--key")).toAbsolutePath();

        Database.Config db = TestPostgres.scratch("launcher local");
        Files.writeString(dir.resolve("feed-token"), "t".repeat(40) + "\n");
        Files.createDirectories(dir.resolve("logs"));
        Path downloads = Files.createDirectories(dir.resolve("downloads"));
        String deployment = String.join("\n",
                "database.user = " + TestPostgres.USER,
                "database.pool = 4",
                "bus = postgres",
                "realms = " + realm,
                "world.1.name = 1",
                "world.1.realm = " + realm,
                "world.1.data_root = " + root,
                "world.1.conf = " + conf,
                "world.1.overrides = server_port=" + game + ", world_feed=" + feed
                        + ", world_feed_token_file=" + dir.resolve("feed-token") + ", stop_countdown_seconds=0" + webSocket,
                "world.1.log_dir = " + dir.resolve("logs"),
                "admin.scratch = scratch",
                "");
        Path deploymentFile = dir.resolve("deployment.properties");
        Files.writeString(deploymentFile, "database.url = " + db.url() + "\n" + deployment);
        Properties p = new Properties();
        try (Reader r = Files.newBufferedReader(deploymentFile)) {
            p.load(r);
        }
        Worlds worlds = Worlds.boot(DeploymentConfig.of(p, dir));
        Operator operator = Operator.open(deploymentFile, Files.createDirectories(dir.resolve("operator-scratch")));
        operator.accounts().create(PLAYER, WebFixture.PASSWORD, "0.0.0.0");

        Path bake = dir.resolve("bake");
        WebFixture.bake(bake, realm);
        Files.writeString(dir.resolve("launcher.txt"),
                "1 " + (ws == null ? "tcp://127.0.0.1:" + game : "ws://127.0.0.1:" + ws + "/") + "\n");
        Path webProperties = dir.resolve("web.properties");
        Files.writeString(webProperties, String.join("\n",
                "database.url = " + db.url(),
                deployment,
                "map.listen = 127.0.0.1:" + listen,
                "map.feed_token_file = feed-token",
                "map.bake_dir = bake",
                "map.worlds = 1=127.0.0.1:" + feed,
                "map.session_cookie = " + WebFixture.COOKIE,
                "site.public_url = http://127.0.0.1:" + listen,
                "site.launcher = true",
                "site.launcher_addresses = launcher.txt",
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
            for (AutoCloseable c : List.<AutoCloseable>of(web, operator, worlds)) {
                try {
                    c.close();
                } catch (Exception e) {
                    System.err.println("launcher host: closing " + c + ": " + e);
                }
            }
            stopped.countDown();
        }));
        System.out.println("launcher host ready: the website http://127.0.0.1:" + listen + ", world 1 on 127.0.0.1:" + game
                + (ws == null ? "" : " and ws://127.0.0.1:" + ws + "/")
                + "; player " + PLAYER + ", password " + WebFixture.PASSWORD + "; release into " + downloads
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
