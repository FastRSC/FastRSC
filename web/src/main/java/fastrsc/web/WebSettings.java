package fastrsc.web;

import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.AdminApi;
import fastrsc.backbone.admin.Operator;
import fastrsc.web.map.MapSettings;
import fastrsc.web.map.WorldCapacity;
import java.io.Reader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Properties;
import org.jspecify.annotations.Nullable;

/**
 * The website's settings, one properties file ({@code deploy/web.properties}):
 *
 * <ul>
 *   <li>the world map's, each under {@code map.} ({@link MapSettings});
 *   <li>the deployment as the operator's tools read it ({@link Operator}): {@code database.*}, the realms and each one's
 *       first world, {@code import.*}, and the admin module's {@code admin.map_player_logins},
 *       {@code admin.map_session_days}, {@code admin.map_session_max_days}, {@code admin.scratch} and
 *       {@code admin.max_export_bytes};
 *   <li>the admin API's HTTP surface ({@link AdminApi}), off unless {@code admin.bind} is set: then on that loopback
 *       address and {@code admin.port}, behind {@code admin.secret_file}, for scripts and {@code curl};
 *   <li>sign-up and sign-in, each under {@code site.} ({@link SiteSettings}): the public URL and the providers
 *       (Discord).
 * </ul>
 *
 * Each realm's {@code max_players} ({@link WorldCapacity}) is its first world's conf's, as the realm's other rules are.
 *
 * Paths are relative to the file's folder.
 *
 * @param adminHttp the admin API's HTTP surface; null for none
 */
record WebSettings(
        Path file,
        MapSettings map,
        Accounts.MapPolicy mapPolicy,
        Path scratch,
        AdminApi.@Nullable Settings adminHttp,
        SiteSettings site,
        WorldCapacity capacity) {

    static final String MAP = "map.";

    /**
     * Reads {@code file}, and what the deployment reads besides the database (each realm's first world).
     *
     * @throws IllegalArgumentException naming the key, for a setting missing, unreadable or refused
     */
    static WebSettings load(Path file) throws Exception {
        Properties all = new Properties();
        try (Reader r = Files.newBufferedReader(file, StandardCharsets.UTF_8)) {
            all.load(r);
        }
        Path base = file.toAbsolutePath().getParent();
        Properties map = new Properties();
        for (String key : all.stringPropertyNames()) {
            if (key.startsWith(MAP)) {
                map.setProperty(key.substring(MAP.length()), all.getProperty(key));
            }
        }
        MapSettings mapSettings;
        try {
            mapSettings = MapSettings.of(map, base);
        } catch (IllegalArgumentException e) {
            throw new IllegalArgumentException(MAP + e.getMessage(), e);
        }
        Map<String, Integer> maxPlayers = new LinkedHashMap<>();
        Operator.check(file).forEach((realm, rules) -> maxPlayers.put(realm, rules.maxPlayers()));
        AdminApi.Settings http = null;
        if (all.containsKey("admin.bind")) {
            http = AdminApi.Settings.of(all, base);
            if (!http.bind().getAddress().isLoopbackAddress()) {
                throw new IllegalArgumentException("admin.bind is a loopback address here, not "
                        + http.bind().getAddress().getHostAddress()
                        + ": the website's JVM serves the internet, and the admin API only its own box");
            }
        }
        SiteSettings site = SiteSettings.of(all, base, System::getenv);
        if (site.launcher().enabled() && mapSettings.linkOrigin() == null) {
            throw new IllegalArgumentException("site.launcher needs map.link_origin, where the worlds' JVM endpoints are reached");
        }
        return new WebSettings(
                file.toAbsolutePath(),
                mapSettings,
                AdminApi.Settings.mapPolicy(all),
                AdminApi.Settings.scratch(all, base),
                http,
                site,
                new WorldCapacity(maxPlayers));
    }
}
