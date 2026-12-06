package fastrsc.web.map;

import java.io.IOException;
import java.net.URI;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;
import java.util.function.Consumer;
import openrsc.mapbake.BakedTree;
import org.jspecify.annotations.Nullable;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import org.springframework.beans.factory.config.ConfigurableListableBeanFactory;
import org.springframework.boot.SpringApplication;
import org.springframework.boot.SpringBootConfiguration;
import org.springframework.boot.autoconfigure.EnableAutoConfiguration;
import org.springframework.boot.web.server.context.WebServerApplicationContext;
import org.springframework.boot.web.servlet.ServletRegistrationBean;
import org.springframework.context.ConfigurableApplicationContext;
import org.springframework.context.annotation.Import;
import org.springframework.web.socket.config.annotation.EnableWebSocket;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;

/**
 * The world map of fastrsc's realms, served over HTTP: each realm's 2D and 3D world, baked ahead of time
 * ({@link BakedTree}), under a root of the realm's own named by their content ({@link RealmAddress};
 * {@link RealmsEndpoint} lists them, {@link RealmFiles} serves them), and each world's feed read
 * ({@link FeedClient}) and sent on {@code /api/ws} to the viewers watching it, a staff member logged in
 * ({@link StaffAuth}) seeing everything and anyone else what the anonymous {@link ViewScope} shows; and the browser
 * game client's page ({@link PlayEndpoints}) when the settings name one. {@link CachePolicy} says how long each answer
 * may be kept. It runs until {@link #close}, which leaves the logins' public ids for the next service
 * ({@link KeptIds}); the map's sessions are the {@link StaffLogins}', and outlive it.
 *
 * <p>A host application adds to the same server through {@link Extensions}: its own routes and beans, which may use
 * the service's {@link StaffAuth}, {@link WorldHub} and {@link MapSettings} as beans, and pages of its own under paths
 * of their own.
 */
public final class MapService implements AutoCloseable {

    private static final Logger LOG = LoggerFactory.getLogger(MapService.class);

    /** A realm of the settings, and its bake. */
    public record RealmData(MapSettings.Realm realm, BakedTree tree) {}

    /**
     * What a host application adds to the map's server.
     *
     * @param configurations its {@code @Configuration} and {@code @RestController} classes, set up beside the map's
     *     own: they may inject {@link StaffAuth}, {@link WorldHub}, {@link MapSettings} and any bean of {@code beans}
     * @param beans registers the host's singletons, after the map's and before any configuration is read; a servlet is
     *     one as a {@link ServletRegistrationBean}
     * @param pages pages served beside the map's, each under a path of its own
     */
    public record Extensions(
            List<Class<?>> configurations, Consumer<ConfigurableListableBeanFactory> beans, List<HostPage> pages) {

        /** Nothing added: the map alone. */
        public static final Extensions NONE = new Extensions(List.of(), b -> {}, List.of());

        public Extensions {
            configurations = List.copyOf(configurations);
            pages = List.copyOf(pages);
        }
    }

    /**
     * A page a host serves at {@code path} and under it (a single-page application): the files of {@code location}, a
     * Spring resource location such as {@code classpath:/static-staff/} or {@code file:/srv/staff/}, and its {@code
     * index.html} for any path below that names no file and has no extension. Its {@code assets/}, named by their
     * content as a bundler names them, may be kept for good; everything else of it is {@code no-store}, so a staff
     * session's page is never kept by a cache in front of the service.
     *
     * <p>The root page, at {@code /}, takes only what it names, as every other path is someone else's: its {@code
     * index.html}, its {@code assets/} at {@code /assets/}, and its {@code routes}, path patterns ({@code /play/{world}})
     * each of which loads its {@code index.html}. Its path itself is the host's to serve.
     *
     * @param path {@code /}, or {@code /} and one or more segments, with no {@code /} at the end, under neither {@code
     *     /api} nor a path of the map's own
     * @param routes the root page's routes, none under {@code /api}, {@code /c} or the browser client's paths; none for
     *     another page, which takes every path below its own
     */
    public record HostPage(String path, String location, List<String> routes) {

        /** Paths the map serves itself. */
        private static final List<String> MAPS = List.of("/api", "/c", "/play");

        public HostPage {
            boolean root = path.equals("/");
            if (!root && !path.matches("(/(?!\\.\\.?(/|$))[A-Za-z0-9._-]+)+")) {
                throw new IllegalArgumentException("a page's path is /<segment>…, not " + path);
            }
            for (String m : MAPS) {
                if (path.equals(m) || path.startsWith(m + "/")) {
                    throw new IllegalArgumentException("the map serves " + m + " itself: " + path);
                }
            }
            if (!root && !routes.isEmpty()) {
                throw new IllegalArgumentException("only the root page names routes: " + path);
            }
            for (String r : routes) {
                if (!r.startsWith("/") || r.equals("/") || r.startsWith("/assets/") || r.equals("/index.html")) {
                    throw new IllegalArgumentException("a route is a path of the page's own below /, not " + r);
                }
                String fixed = r.contains("{") ? r.substring(0, r.indexOf('{')) : r;
                if (fixed.equals("/api") || fixed.startsWith("/api/") || fixed.equals("/c") || fixed.startsWith("/c/")
                        || r.equals("/play") || r.equals("/play/") || fixed.equals("/play/web")
                        || fixed.startsWith("/play/web/")) {
                    throw new IllegalArgumentException("the map serves " + r + " itself");
                }
            }
            routes = List.copyOf(routes);
            if (!location.endsWith("/")) {
                location = location + "/";
            }
        }

        /** A page at {@code path} that takes every path below it. */
        public HostPage(String path, String location) {
            this(path, location, List.of());
        }

        public boolean root() {
            return path.equals("/");
        }
    }

    private final ConfigurableApplicationContext context;
    private final MapSettings settings;
    private final List<FeedClient> feeds;
    private final StaffAuth auth;
    private final PageSocket stream;
    private final ScheduledExecutorService upkeep;
    private final RealmAddresses addresses;
    private final WorldHub hub;
    private final @Nullable Path idsFile;
    private final ObjectMapper mapper;

    private MapService(
            ConfigurableApplicationContext context,
            MapSettings settings,
            List<FeedClient> feeds,
            StaffAuth auth,
            PageSocket stream,
            ScheduledExecutorService upkeep,
            RealmAddresses addresses,
            WorldHub hub,
            @Nullable Path idsFile,
            ObjectMapper mapper) {
        this.context = context;
        this.settings = settings;
        this.feeds = feeds;
        this.auth = auth;
        this.stream = stream;
        this.upkeep = upkeep;
        this.addresses = addresses;
        this.hub = hub;
        this.idsFile = idsFile;
        this.mapper = mapper;
    }

    /**
     * Starts serving {@code settings}' realms, whose bakes {@code realms} holds, in the settings' order.
     *
     * @param anonymous what a viewer who has not logged in is sent
     */
    public static MapService start(
            MapSettings settings, List<RealmData> realms, StaffLogins logins, ViewScope anonymous) {
        return start(settings, realms, logins, anonymous, Extensions.NONE);
    }

    /**
     * {@link #start(MapSettings, List, StaffLogins, ViewScope)}, with what a host adds to the server.
     *
     * @param anonymous what a viewer who has not logged in is sent
     */
    @SuppressWarnings("FutureReturnValueIgnored")
    public static MapService start(
            MapSettings settings,
            List<RealmData> realms,
            StaffLogins logins,
            ViewScope anonymous,
            Extensions extensions) {
        ObjectMapper mapper = JsonMapper.builder().build();
        List<FeedWorld> worlds = new ArrayList<>();
        for (MapSettings.FeedAddress a : settings.worlds()) {
            worlds.add(new FeedWorld(a.world()));
        }
        RealmAddresses addresses = new RealmAddresses(realms.stream()
                .map(r -> new RealmAddress(r.realm().key(), r.tree()))
                .toList());
        WorldHub hub = new WorldHub(worlds, anonymous, mapper);
        Path idsFile = settings.publicIdsFile();
        if (idsFile != null) {
            KeptIds kept = KeptIds.take(idsFile, mapper, System.currentTimeMillis());
            if (kept != null && restored(hub, kept)) {
                LOG.info(
                        "took back the public ids of {} login(s)",
                        kept.worlds().values().stream().mapToInt(List::size).sum());
            }
        }
        AtomicReference<@Nullable PageSocket> stream = new AtomicReference<>();
        StaffAuth auth = new StaffAuth(
                logins,
                System::currentTimeMillis,
                token -> {
                    PageSocket s = stream.get();
                    if (s != null) {
                        s.close(token);
                    }
                },
                settings.sessionCookie().name(),
                settings.sessionCookie().former());
        PageSocket mapStream = new PageSocket(
                auth,
                mapper,
                settings.clientAddress(),
                PageBuild.versions(addresses.all().stream().map(RealmAddress::root).toList()));
        mapStream.register("map", new MapTopic(hub));
        auth.onRescope(mapStream::rescope);
        stream.set(mapStream);

        // The service configures its own logging; Spring Boot would reset it.
        System.setProperty("org.springframework.boot.logging.LoggingSystem", "none");
        List<Class<?>> sources = new ArrayList<>();
        sources.add(App.class);
        sources.addAll(extensions.configurations());
        SpringApplication app = new SpringApplication(sources.toArray(Class<?>[]::new));
        app.setRegisterShutdownHook(false);
        app.addInitializers(ctx -> {
            var beans = ctx.getBeanFactory();
            beans.registerSingleton("mapSettings", settings);
            beans.registerSingleton("staffAuth", auth);
            beans.registerSingleton("pageSocket", mapStream);
            beans.registerSingleton("worldHub", hub);
            beans.registerSingleton("realmAddresses", addresses);
            beans.registerSingleton("cachePolicy", new CachePolicy(addresses.all(), auth, extensions.pages()));
            beans.registerSingleton("hostPages", new HostPages(extensions.pages()));
            ServletRegistrationBean<RealmFiles> files =
                    new ServletRegistrationBean<>(new RealmFiles(addresses.all(), auth), RealmFiles.MAPPING);
            files.setName("realm-files");
            beans.registerSingleton("realmFiles", files);
            extensions.beans().accept(beans);
        });
        ConfigurableApplicationContext context = app.run(
                "--server.address=" + settings.listen().getAddress().getHostAddress(),
                "--server.port=" + settings.listen().getPort(),
                "--spring.config.name=fastrsc-web",
                "--spring.main.banner-mode=off",
                "--spring.main.log-startup-info=false");

        List<FeedClient> feeds = new ArrayList<>();
        int i = 0;
        for (MapSettings.Realm r : settings.realms()) {
            for (MapSettings.FeedAddress a : r.worlds()) {
                String host = a.address().getAddress().getHostAddress();
                URI uri = URI.create("http://" + (host.contains(":") ? "[" + host + "]" : host) + ":"
                        + a.address().getPort());
                feeds.add(new FeedClient(worlds.get(i++), hub, uri, r.feedToken(), mapper));
            }
        }
        // Two threads: the sessions' upkeep waits on the database, and must not hold up the feeds' and viewers'.
        ScheduledExecutorService upkeep = Executors.newScheduledThreadPool(2, r -> {
            Thread t = new Thread(r, "world map upkeep");
            t.setDaemon(true);
            return t;
        });
        upkeep.scheduleWithFixedDelay(
                () -> guarded(() -> {
                    feeds.forEach(FeedClient::checkQuiet);
                    hub.broadcastWorlds();
                }),
                5,
                5,
                TimeUnit.SECONDS);
        AtomicInteger beats = new AtomicInteger();
        upkeep.scheduleWithFixedDelay(
                () -> guarded(() -> {
                    auth.sweep();
                    if (beats.incrementAndGet() % 3 == 0) {
                        auth.revalidate();
                        mapStream.recheck();
                    }
                }),
                5,
                5,
                TimeUnit.SECONDS);
        return new MapService(context, settings, feeds, auth, mapStream, upkeep, addresses, hub, idsFile, mapper);
    }

    private static void guarded(Runnable r) {
        try {
            r.run();
        } catch (RuntimeException e) {
            LOG.warn("world map upkeep failed", e);
        }
    }

    public int port() {
        return ((WebServerApplicationContext) context).getWebServer().getPort();
    }

    public StaffAuth auth() {
        return auth;
    }

    /** Each world's feed as the service reads it, and its viewers. */
    public WorldHub hub() {
        return hub;
    }

    public MapSettings settings() {
        return settings;
    }

    /** The server's beans, the host's among them. */
    public ConfigurableApplicationContext context() {
        return context;
    }

    /** The stream socket's handler. */
    PageSocket stream() {
        return stream;
    }

    /** The realms' content addresses. */
    RealmAddresses addresses() {
        return addresses;
    }

    /** Stops, leaving each login's public id in the settings' {@code public_ids_file} for the next service. */
    @Override
    public void close() {
        upkeep.shutdownNow();
        auth.stop();
        stopFeeds(hub, feeds, idsFile, mapper);
        context.close();
    }

    /**
     * Closes {@code feeds}, having taken {@code hub}'s ids for {@code idsFile} (none when null) first: a feed closing
     * empties its world, which ends every login in it.
     */
    static void stopFeeds(WorldHub hub, List<FeedClient> feeds, @Nullable Path idsFile, ObjectMapper mapper) {
        KeptIds kept = null;
        if (idsFile != null) {
            try {
                kept = hub.keptIds(System.currentTimeMillis());
            } catch (RuntimeException e) {
                LOG.warn("the public ids could not be taken; the next service gives every login a new one", e);
            }
        }
        feeds.forEach(FeedClient::close);
        if (idsFile != null && kept != null) {
            try {
                // The id state after the feeds closed: an id a last frame gave is never given again.
                kept.withIds(hub.idsState()).save(idsFile, mapper);
            } catch (IOException | RuntimeException e) {
                LOG.warn(
                        "the public ids could not be left in {}; the next service gives every login a new one",
                        idsFile,
                        e);
            }
        }
    }

    /** Whether {@code hub} took {@code kept} back; when it could not, it gives every login a new id. */
    private static boolean restored(WorldHub hub, KeptIds kept) {
        try {
            hub.restoreIds(kept);
            return true;
        } catch (RuntimeException e) {
            LOG.warn(
                    "the public ids left by the service before could not be taken back; every login is given a new one",
                    e);
            return false;
        }
    }

    @SpringBootConfiguration
    @EnableAutoConfiguration
    @EnableWebSocket
    @Import({AuthEndpoints.class, RealmsEndpoint.class, WorldsEndpoint.class, RealmCard3d.class,
        MapWeb.class})
    static class App {}
}
