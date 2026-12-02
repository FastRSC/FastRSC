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
 *   <li>{@code site.password_login}: whether the website still takes an account's name and the game password ({@code
 *       POST /api/auth/login}), true unless set false. Off, those sessions end at their next check, and only a
 *       provider's login signs in.
 *   <li>{@code site.game_passwords}: whether the site shows a user's game password, on the account page and the staff
 *       player page, true unless set false. Off, they are hidden: every client logs in with a token instead. The game
 *       password itself and its routes stay.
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
 *       beside its name ({@code Authentic}); none unless set.
 *   <li>{@code site.play_token_unused_seconds}, {@code site.play_token_idle_seconds} and {@code
 *       site.play_tokens_per_minute}: the browser client's login tokens ({@link PlayTokens}), {@value
 *       PlayTokens#UNUSED_SECONDS} s, {@value PlayTokens#IDLE_SECONDS} s and {@value PlayTokens#PER_MINUTE} unless set.
 *   <li>{@code site.launcher}: whether the launcher's and runners' sign-in, their API and the {@code /launcher} and
 *       {@code /link} pages are served (docs/launcher.md), false unless set true; then {@code site.launcher_addresses}
 *       names a file of the worlds' addresses their clients connect to, a line each, {@code <world> <address>} ({@code
 *       wss://}, {@code ws://} or {@code tcp://host:port}), {@code #} a comment; {@code site.launcher_idle_days}, how long
 *       a launcher's or runner's session lasts unused ({@value Launcher#IDLE_DAYS} unless set).
 *   <li>{@code site.invite_codes}: the codes a person's first sign-in must give for it to make their user, comma
 *       separated, each usable any number of times; none by default, when a first sign-in makes the user unasked. A user
 *       made before signs in as ever.
 * </ul>
 */
record SiteSettings(@Nullable URI publicUrl, boolean passwordLogin, List<Provider> providers, int rateReads, int rateWrites,
        Map<String, String> realmLabels, PlayTokens playTokens, boolean gamePasswords,
        Launcher launcher, Invites invites) {

    static final String PREFIX = "site.";
    /** The longest invite code. */
    static final int MAX_INVITE = 64;

    /** No provider, password logins on: what a {@code web.properties} without {@code site.} keys means. */
    static final SiteSettings NONE = new SiteSettings(null, true, List.of(), RateLimit.READS, RateLimit.WRITES, Map.of(),
            PlayTokens.DEFAULT, true, Launcher.OFF, Invites.OPEN);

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
     * The launcher (docs/launcher.md §4): whether it is served, each world's address for its clients, and how long a
     * session lasts unused. A device code lasts {@value #DEVICE_SECONDS} s and is polled at most each {@value
     * #POLL_SECONDS} s.
     */
    record Launcher(boolean enabled, Map<Integer, URI> addresses, int idleDays) {
        static final int IDLE_DAYS = 90;
        static final int DEVICE_SECONDS = 600;
        static final int POLL_SECONDS = 5;
        static final Launcher OFF = new Launcher(false, Map.of(), IDLE_DAYS);

        Launcher {
            addresses = java.util.Collections.unmodifiableMap(new java.util.TreeMap<>(addresses));
        }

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
        String pw = value(all, "password_login");
        String games = value(all, "game_passwords");
        if (games != null && !games.equals("true") && !games.equals("false")) {
            throw new IllegalArgumentException(PREFIX + "game_passwords is true or false, not " + games);
        }
        if (pw != null && !pw.equals("true") && !pw.equals("false")) {
            throw new IllegalArgumentException(PREFIX + "password_login is true or false, not " + pw);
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
        Map<String, String> labels = new java.util.TreeMap<>();
        for (String key : all.stringPropertyNames()) {
            if (key.startsWith(PREFIX + "realm.") && key.endsWith(".label")) {
                String realm = key.substring((PREFIX + "realm.").length(), key.length() - ".label".length());
                String label = value(all, "realm." + realm + ".label");
                if (realm.isEmpty() || realm.contains(".")) {
                    throw new IllegalArgumentException(key + ": a realm's label is site.realm.<key>.label");
                }
                if (label != null) {
                    labels.put(realm, label);
                }
            }
        }
        return new SiteSettings(publicUrl, pw == null || pw.equals("true"), List.copyOf(providers),
                count(all, "rate_limit_reads", RateLimit.READS), count(all, "rate_limit_writes", RateLimit.WRITES),
                Map.copyOf(labels),
                new PlayTokens(count(all, "play_token_unused_seconds", PlayTokens.UNUSED_SECONDS),
                        count(all, "play_token_idle_seconds", PlayTokens.IDLE_SECONDS), count(all, "play_tokens_per_minute",
                                PlayTokens.PER_MINUTE)), games == null || games.equals("true"),
                launcher(all, base), invites(all));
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

    private static Launcher launcher(Properties all, Path base) {
        String on = value(all, "launcher");
        if (on != null && !on.equals("true") && !on.equals("false")) {
            throw new IllegalArgumentException(PREFIX + "launcher is true or false, not " + on);
        }
        int idleDays = count(all, "launcher_idle_days", Launcher.IDLE_DAYS);
        if (!"true".equals(on)) {
            return new Launcher(false, Map.of(), idleDays);
        }
        String file = value(all, "launcher_addresses");
        if (file == null) {
            throw new IllegalArgumentException(PREFIX + "launcher_addresses is needed with " + PREFIX + "launcher");
        }
        Path f = base.resolve(file);
        String text;
        try {
            text = Files.readString(f, StandardCharsets.UTF_8);
        } catch (java.io.IOException e) {
            throw new IllegalArgumentException(PREFIX + "launcher_addresses " + f + " cannot be read: " + e.getMessage(), e);
        }
        return new Launcher(true, addresses(text, f), idleDays);
    }

    /** A launcher addresses file's worlds: {@code <world> <address>} a line, {@code #} a comment. */
    static Map<Integer, URI> addresses(String text, Path file) {
        Map<Integer, URI> out = new LinkedHashMap<>();
        int n = 0;
        for (String raw : text.split("\\R")) {
            n++;
            String line = raw.strip();
            if (line.isEmpty() || line.startsWith("#")) {
                continue;
            }
            String[] parts = line.split("\\s+");
            URI u;
            int world;
            try {
                if (parts.length != 2) {
                    throw new IllegalArgumentException("two fields");
                }
                world = Integer.parseInt(parts[0]);
                u = URI.create(parts[1]);
            } catch (IllegalArgumentException e) {
                throw new IllegalArgumentException(file + ":" + n + ": a world's number and its address, not " + line);
            }
            String scheme = String.valueOf(u.getScheme());
            if (!List.of("ws", "wss", "tcp").contains(scheme) || u.getHost() == null
                    || (scheme.equals("tcp") && u.getPort() < 1) || world < 1 || out.containsKey(world)) {
                throw new IllegalArgumentException(file + ":" + n + ": a world once, its address ws://, wss:// or tcp://host:port, not "
                        + line);
            }
            out.put(world, u);
        }
        return out;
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
