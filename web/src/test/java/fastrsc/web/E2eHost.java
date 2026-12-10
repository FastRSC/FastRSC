package fastrsc.web;

import com.sun.net.httpserver.HttpServer;
import fastrsc.backbone.Database;
import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.Operator;
import fastrsc.backbone.admin.Users;
import fastrsc.server.net.MapEndpoint;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.web.map.MapService;
import fastrsc.web.map.MapSettings;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CountDownLatch;
import openrsc.mapbake.BakedTree;

/**
 * What web/frontend's browser checks ({@code e2e/}) run the website over: a scratch database behind a link they can cut
 * ({@link WebFixture.Link}), its staff account and a player's, each user's Discord login linked, a Discord ({@link
 * FakeProvider}) whose authorization page grants as either, a realm of a real bake with one world fed by {@code
 * e2e/fakes.py} (listening on {@code --feed}) and served on a JVM endpoint of map links ({@link MapEndpoint}), the
 * website's settings for it in {@code <dir>/web.properties}, and a control port taking the fakes'
 * {@code /fake/down}, {@code /fake/up} and {@code /fake/revoke} posts: the database cut and mended, and every session
 * ended by unlinking each Discord login and linking it again. With {@code --serve} it runs the website too, in process;
 * without, a check runs {@code fastrsc-web.jar} on the settings itself. Runs until stopped.
 *
 * <pre>
 * java --enable-native-access=ALL-UNNAMED -cp "$(cat web/build/e2e/classpath.txt)" fastrsc.web.E2eHost
 *     --dir &lt;dir&gt; --bake &lt;bake dir&gt; [--realm kimchi] [--world 1001] [--feed 48372] [--listen 48371] [--control 48373] [--serve]
 * </pre>
 */
final class E2eHost {

    static final String STAFF = "Kestrel";
    static final String PLAYER = "Wren";

    private E2eHost() {}

    public static void main(String[] args) throws Exception {
        Map<String, String> o = options(args);
        Path dir = Files.createDirectories(Path.of(required(o, "--dir")).toAbsolutePath());
        Path bake = Path.of(required(o, "--bake")).toAbsolutePath();
        String realm = o.getOrDefault("--realm", "kimchi");
        int world = Integer.parseInt(o.getOrDefault("--world", "1001"));
        int feed = Integer.parseInt(o.getOrDefault("--feed", "48372"));
        int listen = Integer.parseInt(o.getOrDefault("--listen", "48371"));
        int control = Integer.parseInt(o.getOrDefault("--control", "48373"));

        Database.Config db = TestPostgres.scratch("web e2e");
        String name = TestPostgres.name(db);
        int port = Integer.parseInt(TestPostgres.host().substring(TestPostgres.host().lastIndexOf(':') + 1));
        WebFixture.Link link = new WebFixture.Link(port);
        Path root = Files.createDirectories(dir.resolve("root"));
        Files.writeString(root.resolve("connections.conf"), "");
        Files.writeString(root.resolve("empty.conf"), "");
        java.util.concurrent.atomic.AtomicReference<Operator> keys = new java.util.concurrent.atomic.AtomicReference<>();
        MapEndpoint endpoint = new MapEndpoint(realm, "e2e", id -> keys.get().deployment().mapTokenSecret(id),
                System.err::println);
        endpoint.read(world, java.net.URI.create("http://127.0.0.1:" + feed + "/"));
        String deployment = String.join("\n",
                "database.user = " + TestPostgres.USER,
                "database.pool = 2",
                "realms = radium" + (realm.equals("radium") ? "" : ", " + realm),
                "world.1.name = Authentic 1",
                "world.1.realm = radium",
                "world.1.data_root = root",
                "world.1.conf = empty.conf",
                world == 1 ? "" : "world." + world + ".name = " + world + "\nworld." + world + ".realm = " + realm
                        + "\nworld." + world + ".data_root = root\nworld." + world + ".conf = empty.conf",
                "admin.scratch = scratch",
                "");
        Path operatorProperties = dir.resolve("operator.properties");
        Files.writeString(operatorProperties, "database.url = " + db.url() + "\n" + deployment);
        FakeProvider provider = new FakeProvider();
        Files.writeString(dir.resolve("discord-secret"), FakeProvider.SECRET + "\n");
        List<String> site = new ArrayList<>(provider.settings("discord-secret"));
        site.replaceAll(s -> s.startsWith("site.public_url") ? "site.public_url = http://127.0.0.1:" + listen : s);
        Path webProperties = dir.resolve("web.properties");
        Files.writeString(webProperties, String.join("\n", site) + "\n" + String.join("\n",
                "database.url = jdbc:postgresql://127.0.0.1:" + link.port() + "/" + name,
                deployment,
                "map.listen = 127.0.0.1:" + listen,
                "map.link_origin = ws://127.0.0.1:" + endpoint.port(),
                "map.realms = " + realm,
                "map.realm." + realm + ".bake_dir = " + bake,
                "map.realm." + realm + ".worlds = " + world,
                "map.session_cookie = " + WebFixture.COOKIE,
                ""));
        Operator operator = Operator.open(operatorProperties, Files.createDirectories(dir.resolve("operator-scratch")));
        keys.set(operator);
        try (java.sql.Connection c = operator.deployment().db().connection()) {
            int realmId = (int) HomeDemoHost.one(c, "SELECT id FROM realms WHERE name = '" + realm + "'");
            try (java.sql.Statement s = c.createStatement()) {
                s.execute("INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at, link) VALUES (" + world
                        + ", " + realmId + ", '" + world + "', 1, true, now() + interval '1 day', now(), 'e2e') ON CONFLICT"
                        + " (number) DO UPDATE SET up = true, instance = 1, heartbeat = excluded.heartbeat, link = excluded.link");
            }
            c.commit();
        }
        Accounts accounts = operator.accounts();
        accounts.create(STAFF, WebFixture.PASSWORD, "0.0.0.0");
        accounts.setGroup(STAFF, "Moderator", false);
        accounts.create(PLAYER, WebFixture.PASSWORD, "0.0.0.0");
        Users users = accounts.users();
        Map<String, Long> linked = new java.util.LinkedHashMap<>();
        for (String account : List.of(STAFF, PLAYER)) {
            long user = java.util.Objects.requireNonNull(users.resolve("account:" + account));
            String subject = "e2e-" + account.toLowerCase(java.util.Locale.ROOT);
            users.link(null, user, "discord", subject, false);
            provider.offer(account, subject);
            linked.put(subject, user);
        }

        HttpServer fake = HttpServer.create(new InetSocketAddress(InetAddress.getLoopbackAddress(), control), 4);
        fake.createContext("/fake/", ex -> {
            String what = ex.getRequestURI().getPath().substring("/fake/".length());
            int status = 204;
            try {
                switch (what) {
                    case "down" -> link.cut();
                    case "up" -> link.mend();
                    case "revoke" -> linked.forEach((subject, user) -> {
                        users.unlink(null, user, "discord");
                        users.link(null, user, "discord", subject, false);
                    });
                    default -> status = 404;
                }
            } catch (RuntimeException e) {
                status = 500;
                System.err.println("e2e host: /fake/" + what + " failed: " + e);
            }
            ex.sendResponseHeaders(status, -1);
            ex.close();
        });
        fake.start();

        List<AutoCloseable> open = new ArrayList<>();
        open.add(() -> fake.stop(0));
        open.add(operator);
        open.add(link);
        open.add(provider);
        open.add(endpoint);
        if (o.containsKey("--serve")) {
            WebSettings s = WebSettings.load(webProperties);
            List<MapService.RealmData> realms = new ArrayList<>();
            for (MapSettings.Realm r : s.map().realms()) {
                realms.add(new MapService.RealmData(r, BakedTree.open(r.bakeDir())));
            }
            open.addFirst(WebMain.start(s, realms, List.of()));
        }
        CountDownLatch stopped = new CountDownLatch(1);
        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            for (AutoCloseable c : open) {
                try {
                    c.close();
                } catch (Exception e) {
                    // stopping anyway
                }
            }
            stopped.countDown();
        }));
        System.out.println("e2e host ready: " + webProperties + "; staff " + STAFF + ", player " + PLAYER + ", Discord "
                + provider.base() + "; control http://127.0.0.1:" + control
                + (o.containsKey("--serve") ? "; the website http://127.0.0.1:" + listen + "/map" : ""));
        stopped.await();
    }

    private static Map<String, String> options(String[] args) {
        Map<String, String> o = new LinkedHashMap<>();
        for (int i = 0; i < args.length; i++) {
            if (args[i].equals("--serve")) {
                o.put(args[i], "");
            } else if (args[i].startsWith("--") && i + 1 < args.length) {
                o.put(args[i], args[++i]);
            } else {
                throw new IllegalArgumentException("unknown argument " + args[i]);
            }
        }
        return o;
    }

    private static String required(Map<String, String> o, String key) {
        String v = o.get(key);
        if (v == null) {
            throw new IllegalArgumentException(key + " is required");
        }
        return v;
    }
}
