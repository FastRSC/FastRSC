package fastrsc.web;

import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Properties;
import java.util.function.Function;
import org.jspecify.annotations.Nullable;

/**
 * The website's sign-up and sign-in settings, each under {@code site.} in {@code web.properties}:
 *
 * <ul>
 *   <li>{@code site.public_url}: the site as browsers reach it ({@code https://fastrsc.example}), which each provider's
 *       redirect URI is made from: {@code <public_url>/api/auth/oauth/<provider>/callback}. Needed once a provider is.
 *   <li>{@code site.oauth.providers}: the providers offered, in order ({@code discord}); none by default. Each one's
 *       {@code site.oauth.<id>.client_id}, and its secret from {@code client_secret_file} (a file's first line) or
 *       {@code client_secret_env} (an environment variable's name), never the properties themselves. {@code discord}
 *       knows Discord's endpoints; another provider names its {@code authorize_url}, {@code token_url}, {@code
 *       user_url}, {@code scope}, {@code name}, and the user object's {@code subject_field}, {@code username_field},
 *       {@code display_field} and {@code avatar_field}, any of which also overrides Discord's. {@code pkce} (true unless
 *       set false) sends an S256 code challenge.
 *   <li>{@code site.rate_limit_reads} and {@code site.rate_limit_writes}: the sign-up routes' requests a minute of one
 *       address ({@link RateLimit}), {@value RateLimit#READS} and {@value RateLimit#WRITES} unless set.
 *   <li>{@code site.realm.<key>.label}: the few words the home page's card of the realm (its key as the map's) shows
 *       beside its name ({@code Authentic}); none unless set. {@code site.realm.<key>.label_href}, where a click on the
 *       label leads instead of the realm's play page: a path of the site's, starting with {@code /} ({@code
 *       /faq#what-custom-content-does-kimchi-have}), or an https URL; unset, the label is plain.
 *   <li>{@code site.play_token_unused_seconds}, {@code site.play_token_idle_seconds} and {@code
 *       site.play_tokens_per_minute}: the browser client's login tokens ({@link PlayTokens}), {@value
 *       PlayTokens#UNUSED_SECONDS} s, {@value PlayTokens#IDLE_SECONDS} s and {@value PlayTokens#PER_MINUTE} unless set.
 *   <li>{@code site.map_tokens_per_minute} and {@code site.map_tokens_per_address_minute}: the map tokens ({@code POST
 *       /api/map/token}) minted a minute for one login and for one address ({@link MapTokenLimits}), {@value
 *       MapTokenLimits#PER_LOGIN} and {@value MapTokenLimits#PER_ADDRESS} unless set.
 *   <li>{@code site.launcher}: whether the launcher's and runners' sign-in, their API and the {@code /launcher} and
 *       {@code /link} pages are served (docs/launcher.md), false unless set true, its worlds' links those of the world
 *       list ({@code map.link_origin}, which it needs); {@code site.launcher_idle_days}, how long a launcher's or runner's
 *       session lasts unused ({@value Launcher#IDLE_DAYS} unless set).
 *   <li>{@code site.bot_compiler}: the bot-lang compiler ({@code bot-lang-compile}) a hosted bot's assign runs
 *       (docs/hosted-engine.md §12.2), none unless set, when assigns answer 503; {@code site.bot_compiles_at_once}
 *       ({@value Hosted#AT_ONCE} unless set), {@code site.bot_compile_seconds} ({@value Hosted#SECONDS} unless set) and
 *       {@code site.bot_compile_mib}, each compile's heap ({@value Hosted#MIB} unless set).
 *   <li>{@code site.invite_codes}: the codes a person's first sign-in must give for it to make their user, comma
 *       separated, each usable any number of times; none by default, when a first sign-in makes the user unasked. A user
 *       made before signs in as ever.
 * </ul>
 */
record SiteSettings(@Nullable URI publicUrl, List<Provider> providers, int rateReads, int rateWrites,
        Map<String, RealmLabel> realmLabels, PlayTokens playTokens, MapTokenLimits mapTokens, Launcher launcher, Invites invites,
        Hosted hosted) {

    static final String PREFIX = "site.";

    /** A realm's label on its home page card, and where a click on it leads; none, the label is plain. */
    record RealmLabel(String text, @Nullable String href) {
    }

    /** The longest invite code. */
    static final int MAX_INVITE = 64;

    /** No provider: what a {@code web.properties} without {@code site.} keys means. */
    static final SiteSettings NONE = new SiteSettings(null, List.of(), RateLimit.READS, RateLimit.WRITES, Map.of(),
            PlayTokens.DEFAULT, MapTokenLimits.DEFAULT, Launcher.OFF, Invites.OPEN, Hosted.NONE);

    /**
     * The hosted bots' compiles (docs/hosted-engine.md §12.2): the bot-lang compiler the website runs on an assign
     * ({@code bot-lang-compile}), none for no assigns; at most {@code atOnce} at once, one a user, each given {@code
     * seconds} and a heap of {@code mib} MiB.
     */
    record Hosted(@Nullable Path compiler, int atOnce, int seconds, int mib) {
        static final int AT_ONCE = 2;
        static final int SECONDS = 20;
        static final int MIB = 512;
        static final Hosted NONE = new Hosted(null, AT_ONCE, SECONDS, MIB);
    }

    /**
     * The login tokens the website mints for its signed-in user's browser client ({@code POST /api/play/token}): one opens
     * a login for {@code unusedSeconds} after it is minted, and for {@code idleSeconds} after each login it opened and
     * that login's logout, so the client logs in again after a lost connection; a user is minted at most {@code
     * perMinute} a minute.
     */
    record PlayTokens(int unusedSeconds, int idleSeconds, int perMinute) {
        static final int UNUSED_SECONDS = 120;
        static final int IDLE_SECONDS = 900;
        static final int PER_MINUTE = 10;
        static final PlayTokens DEFAULT = new PlayTokens(UNUSED_SECONDS, IDLE_SECONDS, PER_MINUTE);
    }

    /**
     * The map tokens the website mints ({@code POST /api/map/token}, docs/2026-11-24-world-map.md §7.2) a minute, by the
     * fixed minutes of {@link RateLimit}: at most {@code perLogin} for one signed-in login, and {@code perAddress} for one
     * client address, signed in or not. A page asks one as it opens a link and renews it each minute; a login holds at
     * most 16 links of a JVM, and an address 8.
     */
    record MapTokenLimits(int perLogin, int perAddress) {
        static final int PER_LOGIN = 30;
        static final int PER_ADDRESS = 120;
        static final MapTokenLimits DEFAULT = new MapTokenLimits(PER_LOGIN, PER_ADDRESS);
    }

    /**
     * The launcher (docs/launcher.md §4): whether it is served, and how long a session lasts unused. A device code lasts {@value #DEVICE_SECONDS} s and is polled at most each {@value
     * #POLL_SECONDS} s.
     */
    record Launcher(boolean enabled, int idleDays) {
        static final int IDLE_DAYS = 90;
        static final int DEVICE_SECONDS = 600;
        static final int POLL_SECONDS = 5;
        static final Launcher OFF = new Launcher(false, IDLE_DAYS);

        long idleMs() {
            return idleDays * 86_400_000L;
        }
    }

    /**
     * An OAuth 2 authorization-code provider: its id (the path's), the name the page shows, its endpoints, the scope asked
     * (Discord's {@code identify}: no email), whether PKCE is sent, and the user object's fields.
     */
    record Provider(String id, String name, String clientId, String clientSecret, URI authorizeUrl, URI tokenUrl, URI userUrl, String scope,
            boolean pkce, String subjectField, String usernameField, String displayField, String avatarField) {

        @Override
        public String toString() {
            return "Provider[" + id + ", client " + clientId + ", secret hidden]";
        }
    }

    /** Discord's endpoints and user object (https://discord.com/developers/docs/topics/oauth2, resources/user). */
    private static final Map<String, String> DISCORD = Map.of(
            "name", "Discord",
            "authorize_url", "https://discord.com/oauth2/authorize",
            "token_url", "https://discord.com/api/oauth2/token",
            "user_url", "https://discord.com/api/users/@me",
            "scope", "identify",
            "subject_field", "id",
            "username_field", "username",
            "display_field", "global_name",
            "avatar_field", "avatar");

    /** The redirect URI the provider sends the browser back to, which its app must list exactly. */
    URI redirectUri(Provider p) {
        if (publicUrl == null) {
            throw new IllegalStateException("no site.public_url");
        }
        String base = publicUrl.toString();
        return URI.create((base.endsWith("/") ? base.substring(0, base.length() - 1) : base) + "/api/auth/oauth/" + p.id() + "/callback");
    }

    /** The invite codes a first sign-in gives to make its user; none, sign-up is open. */
    record Invites(List<String> codes) {
        static final Invites OPEN = new Invites(List.of());

        Invites {
            codes = List.copyOf(codes);
        }

        /** Whether a first sign-in makes its user only with a code. */
        boolean required() {
            return !codes.isEmpty();
        }

        /** Whether {@code code} is one of the codes, each compared in constant time. */
        boolean admit(@Nullable String code) {
            if (code == null) {
                return false;
            }
            byte[] given = code.strip().getBytes(StandardCharsets.UTF_8);
            boolean found = false;
            for (String c : codes) {
                found |= java.security.MessageDigest.isEqual(c.getBytes(StandardCharsets.UTF_8), given);
            }
            return found;
        }

        @Override
        public String toString() {
            return "Invites[" + codes.size() + " codes hidden]";
        }
    }

    @Nullable
    Provider provider(String id) {
        for (Provider p : providers) {
            if (p.id().equals(id)) {
                return p;
            }
        }
        return null;
    }

    /**
     * The {@code site.} keys of {@code all}; {@code env} reads an environment variable. Paths are relative to {@code base}.
     *
     * @throws IllegalArgumentException naming the key, for a setting missing, unreadable or refused
     */
    static SiteSettings of(Properties all, Path base, Function<String, @Nullable String> env) {
        String url = value(all, "public_url");
        URI publicUrl = null;
        if (url != null) {
            publicUrl = URI.create(url);
            if (!List.of("https", "http").contains(String.valueOf(publicUrl.getScheme())) || publicUrl.getHost() == null
                    || publicUrl.getQuery() != null || publicUrl.getFragment() != null) {
                throw new IllegalArgumentException(PREFIX + "public_url is an http(s) URL with no query, not " + url);
            }
        }
        List<Provider> providers = new ArrayList<>();
        String list = value(all, "oauth.providers");
        if (list != null) {
            for (String id : list.split(",")) {
                String p = id.strip();
                if (p.isEmpty()) {
                    continue;
                }
                if (!p.matches("[a-z][a-z0-9_-]{0,31}")) {
                    throw new IllegalArgumentException(PREFIX + "oauth.providers names " + p + ": a provider is a lower-case word");
                }
                providers.add(provider(all, base, env, p));
            }
            if (!providers.isEmpty() && publicUrl == null) {
                throw new IllegalArgumentException(PREFIX + "public_url is needed for a provider's redirect URI");
            }
        }
        Map<String, RealmLabel> labels = realmLabels(all);
        return new SiteSettings(publicUrl, List.copyOf(providers),
                count(all, "rate_limit_reads", RateLimit.READS), count(all, "rate_limit_writes", RateLimit.WRITES),
                labels,
                new PlayTokens(count(all, "play_token_unused_seconds", PlayTokens.UNUSED_SECONDS),
                        count(all, "play_token_idle_seconds", PlayTokens.IDLE_SECONDS), count(all, "play_tokens_per_minute",
                                PlayTokens.PER_MINUTE)),
                new MapTokenLimits(count(all, "map_tokens_per_minute", MapTokenLimits.PER_LOGIN),
                        count(all, "map_tokens_per_address_minute", MapTokenLimits.PER_ADDRESS)),
                launcher(all), invites(all), hosted(all, base));
    }

    private static Hosted hosted(Properties all, Path base) {
        String compiler = value(all, "bot_compiler");
        return new Hosted(compiler == null ? null : base.resolve(compiler), count(all, "bot_compiles_at_once", Hosted.AT_ONCE),
                count(all, "bot_compile_seconds", Hosted.SECONDS), count(all, "bot_compile_mib", Hosted.MIB));
    }

    private static Map<String, RealmLabel> realmLabels(Properties all) {
        Map<String, RealmLabel> labels = new java.util.TreeMap<>();
        for (String key : all.stringPropertyNames()) {
            for (String suffix : List.of(".label", ".label_href")) {
                if (!key.startsWith(PREFIX + "realm.") || !key.endsWith(suffix)) {
                    continue;
                }
                String realm = key.substring((PREFIX + "realm.").length(), key.length() - suffix.length());
                if (realm.isEmpty() || realm.contains(".")) {
                    throw new IllegalArgumentException(key + ": a realm's label is site.realm.<key>" + suffix);
                }
                String label = value(all, "realm." + realm + ".label");
                String href = value(all, "realm." + realm + ".label_href");
                if (href != null && label == null) {
                    throw new IllegalArgumentException(key + " links a label that site.realm." + realm + ".label does not set");
                }
                if (label != null) {
                    labels.put(realm, new RealmLabel(label, href == null ? null : labelHref(key, href)));
                }
            }
        }
        return Map.copyOf(labels);
    }

    /** A label's link: a path of the site's own ({@code /faq#a}), or an https URL. */
    private static String labelHref(String key, String href) {
        if (href.startsWith("/") && !href.startsWith("//") && !href.contains("\\") && href.chars().noneMatch(c -> c <= ' ')) {
            return href;
        }
        URI u;
        try {
            u = new URI(href);
        } catch (java.net.URISyntaxException e) {
            u = null;
        }
        if (u == null || !"https".equals(u.getScheme()) || u.getHost() == null) {
            throw new IllegalArgumentException(key + " is a path of the site's, starting with /, or an https URL, not " + href);
        }
        return href;
    }

    private static Invites invites(Properties all) {
        String list = value(all, "invite_codes");
        List<String> out = new ArrayList<>();
        if (list != null) {
            for (String c : list.split(",")) {
                String code = c.strip();
                if (code.isEmpty()) {
                    continue;
                }
                if (code.length() > MAX_INVITE || !code.chars().allMatch(ch -> ch > ' ' && ch < 127)) {
                    throw new IllegalArgumentException(PREFIX + "invite_codes holds a code of more than " + MAX_INVITE
                            + " characters, or of a space or a character outside ASCII");
                }
                out.add(code);
            }
        }
        return new Invites(out);
    }

    private static Launcher launcher(Properties all) {
        String on = value(all, "launcher");
        if (on != null && !on.equals("true") && !on.equals("false")) {
            throw new IllegalArgumentException(PREFIX + "launcher is true or false, not " + on);
        }
        if (value(all, "launcher_addresses") != null) {
            throw new IllegalArgumentException(PREFIX + "launcher_addresses is gone: each world's link is its JVM's endpoint,"
                    + " which the world publishes; set map.link_origin, the origin those endpoints are reached at");
        }
        return new Launcher("true".equals(on), count(all, "launcher_idle_days", Launcher.IDLE_DAYS));
    }

    private static int count(Properties all, String key, int otherwise) {
        String v = value(all, key);
        if (v == null) {
            return otherwise;
        }
        try {
            int n = Integer.parseInt(v);
            if (n > 0) {
                return n;
            }
        } catch (NumberFormatException e) {
            // refused below
        }
        throw new IllegalArgumentException(PREFIX + key + " is a count above 0, not " + v);
    }

    private static Provider provider(Properties all, Path base, Function<String, @Nullable String> env, String id) {
        String at = "oauth." + id + ".";
        Map<String, String> known = id.equals("discord") ? DISCORD : Map.of();
        Map<String, String> v = new LinkedHashMap<>();
        for (String key : List.of("name", "authorize_url", "token_url", "user_url", "scope", "subject_field", "username_field",
                "display_field", "avatar_field")) {
            String s = value(all, at + key);
            if (s == null) {
                s = key.equals("name") && known.isEmpty() ? id : known.get(key);
            }
            if (s == null) {
                if (key.equals("username_field") || key.equals("display_field") || key.equals("avatar_field")) {
                    s = "";
                } else {
                    throw new IllegalArgumentException(PREFIX + at + key + " is missing");
                }
            }
            v.put(key, s);
        }
        String clientId = value(all, at + "client_id");
        if (clientId == null) {
            throw new IllegalArgumentException(PREFIX + at + "client_id is missing");
        }
        String file = value(all, at + "client_secret_file");
        String var = value(all, at + "client_secret_env");
        if ((file == null) == (var == null)) {
            throw new IllegalArgumentException(PREFIX + at + "client_secret_file or " + PREFIX + at
                    + "client_secret_env names the client secret, one of them");
        }
        String secret;
        if (file != null) {
            Path f = base.resolve(file);
            try {
                secret = Files.readString(f, StandardCharsets.UTF_8).lines().findFirst().orElse("").strip();
            } catch (java.io.IOException e) {
                throw new IllegalArgumentException(PREFIX + at + "client_secret_file " + f + " cannot be read: " + e.getMessage(), e);
            }
        } else {
            String s = env.apply(var);
            secret = s == null ? "" : s.strip();
        }
        if (secret.isEmpty()) {
            throw new IllegalArgumentException(PREFIX + at + "client secret is empty");
        }
        String pkce = value(all, at + "pkce");
        return new Provider(id, v.get("name"), clientId, secret, uri(at + "authorize_url", v.get("authorize_url")),
                uri(at + "token_url", v.get("token_url")), uri(at + "user_url", v.get("user_url")), v.get("scope"),
                pkce == null || pkce.equals("true"), v.get("subject_field"), v.get("username_field"), v.get("display_field"),
                v.get("avatar_field"));
    }

    private static URI uri(String key, String s) {
        URI u = URI.create(s);
        if (!List.of("https", "http").contains(String.valueOf(u.getScheme()))) {
            throw new IllegalArgumentException(PREFIX + key + " is an http(s) URL, not " + s);
        }
        return u;
    }

    private static @Nullable String value(Properties all, String key) {
        String s = all.getProperty(PREFIX + key);
        return s == null || s.isBlank() ? null : s.strip();
    }
}
