package fastrsc.web;

import fastrsc.backbone.admin.AdminApi;
import fastrsc.backbone.admin.Operator;
import fastrsc.web.map.MapService;
import fastrsc.web.map.MapSettings;
import fastrsc.web.map.StaffAuth;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.atomic.AtomicReference;
import java.util.function.Consumer;
import java.util.function.LongSupplier;
import openrsc.mapbake.BakedTree;
import org.jspecify.annotations.Nullable;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.boot.web.servlet.FilterRegistrationBean;
import org.springframework.core.Ordered;

/**
 * {@code java -jar fastrsc-web.jar <web.properties>}: the website ({@link WebSettings}), until it is stopped. One JVM
 * serves the world map of every realm and the logins to it, in process over the admin module's accounts
 * ({@link WebSessions}), the users' sign-up and sign-in ({@link SiteEndpoints}, {@link OAuthEndpoints}), the staff routes
 * under {@code /api/staff} ({@link StaffGuard}, {@link StaffEndpoints}, {@link UserAdminEndpoints},
 * {@link IpSanctionEndpoints}) and the website's pages ({@link #PAGES}): the home page at {@code /} ({@link Home}), the map's at {@code /map}; with {@code admin.bind}
 * set, the admin API's HTTP surface on loopback too. The realms run without it.
 *
 * <p>The map needs no database. Started while the database cannot be reached, it serves the map and opens the
 * deployment once the database answers ({@link Backend}); meanwhile a session the map answered for before stays
 * served, a cookie it never answered for is shown the public's map with a notice, and a staff route answers 503 {@code
 * database_unavailable}. Exits 2 on settings it cannot use, a realm whose bake is missing, stale or changed, and a
 * deployment the database refuses.
 */
public final class WebMain implements AutoCloseable {

    static {
        // Before the first logger: the map's console config, unless the user names one.
        if (System.getProperty("logback.configurationFile") == null) {
            System.setProperty("logback.configurationFile", "fastrsc/web/logback.xml");
        }
    }

    private static final Logger LOG = LoggerFactory.getLogger(WebMain.class);

    /** The bot program builder's demo: public, linked from nowhere, kept out of search engines by its own page. */
    static final String LAB = "/lab/bots";

    /**
     * The website's pages (web/frontend, docs/web-frontend.md), each a bundle the jar holds under {@code
     * fastrsc/web/pages/}, served at its path.
     */
    static final List<MapService.HostPage> PAGES = List.of(
            new MapService.HostPage("/", "classpath:/fastrsc/web/pages/home/", Home.ROUTES),
            new MapService.HostPage(Home.MAP, "classpath:/fastrsc/web/pages/world/"),
            new MapService.HostPage(LAB, "classpath:/fastrsc/web/pages/lab/"));

    /** How long the website waits for a database connection, from its pool or the server, before it gives up a call. */
    static final Duration CONNECT_TIMEOUT = Duration.ofSeconds(2);

    /**
     * An API request this long or longer is logged with where its time went ({@link SlowRequests}), and so is the process
     * not running this long ({@link StallWatch}).
     */
    static final Duration SLOW = Duration.ofSeconds(1);

    private final MapService map;
    private final Backend backend;
    private final ScheduledExecutorService timer;
    private final StaffPosts posts;
    private final StaffEditsHub edits;
    private final StallWatch stalls;
    private @Nullable AdminApi http;
    private boolean closing;

    private WebMain(
            MapService map, Backend backend, ScheduledExecutorService timer, StaffPosts posts, StaffEditsHub edits, StallWatch stalls) {
        this.map = map;
        this.backend = backend;
        this.timer = timer;
        this.posts = posts;
        this.edits = edits;
        this.stalls = stalls;
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 1) {
            System.err.println("usage: fastrsc-web <web.properties>");
            System.exit(2);
        }
        WebSettings settings;
        try {
            settings = WebSettings.load(Path.of(args[0]));
        } catch (Exception e) {
            System.err.println(args[0] + ": " + e.getMessage());
            System.exit(2);
            return;
        }
        List<MapService.RealmData> realms = new ArrayList<>();
        List<String> unusable = new ArrayList<>();
        for (MapSettings.Realm r : settings.map().realms()) {
            try {
                realms.add(new MapService.RealmData(r, BakedTree.open(r.bakeDir())));
            } catch (BakedTree.Unusable e) {
                unusable.add("realm " + r.key() + ": " + e.getMessage() + "; bake it with\n  "
                        + r.bake().command(r.bakeDir()));
            }
        }
        if (!unusable.isEmpty()) {
            System.err.println(args[0] + ": the map serves only a bake made ahead of time (docs/deploy.md, Baking the map)");
            unusable.forEach(System.err::println);
            System.exit(2);
            return;
        }
        WebMain web;
        try {
            web = start(settings, realms, List.of());
        } catch (Backend.Refused e) {
            System.err.println(args[0] + ": the database refused the deployment: " + e.getMessage());
            System.exit(2);
            return;
        } catch (RuntimeException e) {
            LOG.error("the website could not start", e);
            System.exit(1);
            return;
        }
        CountDownLatch stopped = new CountDownLatch(1);
        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            web.close();
            stopped.countDown();
        }));
        LOG.info(
                "the website serves http://{}:{}/map: the map of {}",
                settings.map().listen().getAddress().getHostAddress(),
                web.port(),
                String.join(", ", settings.map().realms().stream().map(MapSettings.Realm::key).toList()));
        stopped.await();
    }

    /**
     * Starts the website: the map at once, and the deployment as soon as the database answers.
     *
     * @param routes more configuration and controller classes for the map's server, beside the website's own
     * @throws Backend.Refused when the database answers but refuses the deployment
     */
    static WebMain start(WebSettings settings, List<MapService.RealmData> realms, List<Class<?>> routes)
            throws Backend.Refused {
        return start(settings, realms, routes, System::currentTimeMillis);
    }

    /** As above, the sign-up routes' rate limit ({@link RateLimit}) counting its minutes by {@code clock}, epoch ms. */
    static WebMain start(
            WebSettings settings, List<MapService.RealmData> realms, List<Class<?>> routes, LongSupplier clock)
            throws Backend.Refused {
        return start(settings, realms, routes, () -> {
            Files.createDirectories(settings.scratch());
            return Operator.open(settings.file(), settings.scratch(), CONNECT_TIMEOUT);
        }, clock);
    }

    static WebMain start(
            WebSettings settings,
            List<MapService.RealmData> realms,
            List<Class<?>> routes,
            Backend.Opener opener,
            LongSupplier clock)
            throws Backend.Refused {
        ScheduledExecutorService timer = Executors.newSingleThreadScheduledExecutor(r -> {
            Thread t = new Thread(r, "website upkeep");
            t.setDaemon(true);
            return t;
        });
        Consumer<String> log = LOG::info;
        // The website, once made, is told the deployment opened: always after, as the backend starts only then.
        AtomicReference<@Nullable WebMain> made = new AtomicReference<>();
        // The website's public_clients_only holds for what the deployment relates and holds by address as the worlds' does.
        Backend.Opener open = () -> {
            Operator op = opener.open();
            if (settings.map().clientAddress().publicOnly()) {
                op.accounts().publicClientsOnly();
            }
            return op;
        };
        Backend backend = new Backend(
                open, op -> Objects.requireNonNull(made.get()).opened(op, settings), log,
                LoggerFactory.getLogger(Backend.class)::warn, System::nanoTime);
        List<Class<?>> configurations = new ArrayList<>();
        configurations.add(StaffErrors.class);
        configurations.add(Home.class);
        configurations.add(SiteEndpoints.class);
        configurations.add(OAuthEndpoints.class);
        configurations.add(UserAdminEndpoints.class);
        configurations.add(IpSanctionEndpoints.class);
        configurations.add(StaffEndpoints.class);
        configurations.add(MapTokenEndpoint.class);
        configurations.add(StaffEditEndpoints.class);
        configurations.add(AuctionEndpoints.class);
        configurations.add(LauncherEndpoints.class);
        configurations.add(SiteBoot.class);
        configurations.add(SiteIcons.class);
        WebSessions sessions = new WebSessions(backend, settings.mapPolicy());
        StaffPosts posts = new StaffPosts(log);
        StaffEditsHub edits = new StaffEditsHub(posts, log);
        configurations.addAll(routes);
        MapService.Links links = new MapService.Links(
                new fastrsc.web.map.WorldLinks(settings.map().linkOrigin(),
                        () -> backend.call(op -> op.deployment().links()), System::nanoTime),
                new fastrsc.web.map.MapTokens(() -> backend.call(op -> op.deployment().mapTokenKey()),
                        tools.jackson.databind.json.JsonMapper.builder().build(), System::currentTimeMillis));
        MapService map;
        try {
            map = MapService.start(
                    settings.map(),
                    realms,
                    sessions,
                    links,
                    new MapService.Extensions(
                            configurations,
                            beans -> {
                                beans.registerSingleton("fastrscBackend", backend);
                                beans.registerSingleton("fastrscSessions", sessions);
                                beans.registerSingleton("fastrscStaffPosts", posts);
                                beans.registerSingleton("fastrscStaffEdits", edits);
                                beans.registerSingleton("fastrscSite", settings.site());
                                beans.registerSingleton("fastrscMapPolicy", settings.mapPolicy());
                                beans.registerSingleton("fastrscWorldCapacity", settings.capacity());
                                FilterRegistrationBean<SlowRequests> slow = new FilterRegistrationBean<>(
                                        new SlowRequests(SLOW, LoggerFactory.getLogger(SlowRequests.class)::warn));
                                slow.setOrder(Ordered.HIGHEST_PRECEDENCE);
                                slow.addUrlPatterns(SlowRequests.PATTERNS);
                                beans.registerSingleton("fastrscSlowRequests", slow);
                                MapSettings mapSettings = beans.getBean(MapSettings.class);
                                FilterRegistrationBean<RateLimit> limit = new FilterRegistrationBean<>(new RateLimit(
                                        mapSettings.clientAddress(), clock, settings.site().rateReads(),
                                        settings.site().rateWrites()));
                                limit.setOrder(Ordered.HIGHEST_PRECEDENCE + 5);
                                limit.addUrlPatterns(RateLimit.PATTERNS);
                                beans.registerSingleton("fastrscRateLimit", limit);
                                StaffAuth auth = beans.getBean(StaffAuth.class);
                                FilterRegistrationBean<StaffGuard> guard =
                                        new FilterRegistrationBean<>(new StaffGuard(backend, auth));
                                guard.setOrder(Ordered.HIGHEST_PRECEDENCE + 10);
                                guard.addUrlPatterns(StaffGuard.PATTERNS);
                                beans.registerSingleton("staffGuard", guard);
                                boolean client = mapSettings.play() != null;
                                FilterRegistrationBean<SignInGate> gate = new FilterRegistrationBean<>(new SignInGate(auth, client,
                                        settings.site().launcher().enabled()));
                                gate.setOrder(Ordered.HIGHEST_PRECEDENCE + 11);
                                gate.addUrlPatterns(SignInGate.patterns(client, settings.site().launcher().enabled()));
                                beans.registerSingleton("signInGate", gate);
                            },
                            PAGES));
        } catch (RuntimeException e) {
            timer.shutdownNow();
            throw e;
        }
        // A session the logins answer for in another scope: the worlds end its map links, whose pages ask for tokens in it
        // (docs/2026-11-24-world-map.md §7.2). Its end is the logins' own news.
        StaffAuth mapAuth = map.auth();
        mapAuth.onRescope(token -> {
            StaffAuth.Session s = mapAuth.known(token);
            if (s == null) {
                return;
            }
            String session = s.login().session();
            long at = s.checkedMs();
            timer.execute(() -> {
                try {
                    backend.call(op -> {
                        op.accounts().mapSessionRescoped(session, at);
                        return null;
                    });
                } catch (RuntimeException e) {
                    LOG.warn("map session {}: its change could not be told the worlds: {}", session, e.toString());
                }
            });
        });
        WebMain web = new WebMain(
                map, backend, timer, posts, edits, new StallWatch(SLOW, LoggerFactory.getLogger(StallWatch.class)::warn));
        made.set(web);
        try {
            backend.start(timer);
        } catch (Backend.Refused | RuntimeException e) {
            web.close();
            throw e;
        }
        return web;
    }

    /**
     * Once the deployment opens: the staff Discord channel's webhooks its confs name ({@link StaffPosts}), and the admin
     * API's HTTP surface, when the settings ask for it, unless closing.
     */
    private synchronized void opened(Operator op, WebSettings settings) {
        if (!closing) {
            posts.opened(op);
            edits.opened(op);
        }
        AdminApi.Settings s = settings.adminHttp();
        if (s == null || http != null || closing) {
            return;
        }
        try {
            http = AdminApi.start(op.accounts(), s, line -> LOG.info("{}", line));
            LOG.info("the admin API listens on {}", http.address());
        } catch (Exception e) {
            LOG.error("the admin API could not start on {}", s.bind(), e);
        }
    }

    int port() {
        return map.port();
    }

    MapService map() {
        return map;
    }

    Backend backend() {
        return backend;
    }

    @Nullable
    synchronized AdminApi http() {
        return http;
    }

    /**
     * Stops the map, then the deployment; the backend's close waits for an opening in flight, so the admin API it may
     * have started is closed after it.
     */
    @Override
    public void close() {
        synchronized (this) {
            closing = true;
        }
        timer.shutdownNow();
        stalls.close();
        map.close();
        edits.close();
        posts.close();
        backend.close();
        AdminApi h;
        synchronized (this) {
            h = http;
            http = null;
        }
        if (h != null) {
            h.close();
        }
    }
}
