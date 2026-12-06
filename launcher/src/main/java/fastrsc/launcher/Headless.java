package fastrsc.launcher;

import java.io.IOException;
import java.io.PrintStream;
import java.io.Reader;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.time.Duration;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.OptionalInt;
import java.util.Properties;
import java.util.concurrent.CountDownLatch;
import java.util.function.Supplier;

/**
 * The launcher with no window (docs/launcher-tunnel.md §3.2), for a machine with no display: no class of AWT, Swing or
 * FlatLaf is loaded on its paths. {@code tunnel} is the one command to run: it updates the launcher as the window's
 * start does, signs in by the device codes it prints when not signed in, waiting until one is approved, prints what a
 * client connects with once the realms' ports are bound, and holds the ports and the links in the foreground until it is
 * stopped; the rest do what the window's controls do, on the same files.
 *
 * <pre>
 * tunnel [--no-update]                    run, updating first (--no-update: only says a newer launcher is out)
 * token [--regenerate]                    the machine token; --regenerate makes a new one and writes it to every client
 * characters                              each realm's characters, each one's world there, by its file
 * world &lt;character&gt; &lt;realm&gt; &lt;n|default&gt;   a character's world in a realm
 * ports [&lt;realm&gt; &lt;port&gt;]                 the realms' ports; with a realm and a port, that one set for the next start
 * connection &lt;realm&gt; [&lt;character&gt;]      what a client of the user's own connects with: host, port, the token, the key
 * </pre>
 *
 * Standard output carries what it says, standard error what went wrong; neither ever a token but the machine token, from
 * {@code token}, {@code connection} and {@code tunnel}'s connection block.
 */
final class Headless {

    static final List<String> COMMANDS = List.of("tunnel", "token", "characters", "world", "ports", "connection");

    /** Each command's own options. */
    private static final Map<String, List<String>> FLAGS =
            Map.of("tunnel", List.of("--no-update"), "token", List.of("--regenerate"));

    private final SiteApi api;
    private final Places places;
    private final List<byte[]> trusted;
    private final MachineToken token;
    private final String label;
    /** This launcher's version: {@link Main#VERSION}, or a test's. */
    private final String version;
    private final PrintStream out = System.out;
    private final PrintStream err = System.err;
    private volatile MachineStore.Machine machine;
    /** The address the realms' ports listen on. */
    private java.net.InetAddress bind = java.net.InetAddress.getLoopbackAddress();

    /** The newer launcher just installed, run in this one's place: its exit status; empty when it did not start. */
    private final Supplier<OptionalInt> successor;

    /** The wait between sign-ins that failed: a sleep, or a test's. */
    private SignIn.Sleep signInWait = Thread::sleep;

    /** The links' options: the launcher's, or a test's. */
    private final openrsc.botlink.BotLink.Options linkOptions;

    Headless(SiteApi api, Places places, List<byte[]> trusted, MachineToken token, String label, String version,
            Supplier<OptionalInt> successor) {
        this(api, places, trusted, token, label, version, Tunnel.linkOptions(), successor);
    }

    Headless(SiteApi api, Places places, List<byte[]> trusted, MachineToken token, String label, String version,
            openrsc.botlink.BotLink.Options linkOptions, Supplier<OptionalInt> successor) {
        this.version = version;
        this.linkOptions = linkOptions;
        this.successor = successor;
        this.api = api;
        this.places = places;
        this.trusted = trusted;
        this.token = token;
        this.label = label;
    }

    /** The realms' ports on {@code address} in place of 127.0.0.1 ({@code --bind}). */
    Headless bind(java.net.InetAddress address) {
        bind = address;
        return this;
    }

    /** {@code wait} in place of the sleep between sign-ins that failed: a test's. */
    Headless signInWait(SignIn.Sleep wait) {
        signInWait = wait;
        return this;
    }

    /** {@code command} with its {@code words}: the exit status. */
    int run(String command, List<String> words) {
        for (String w : words) {
            if (w.startsWith("--") && !FLAGS.getOrDefault(command, List.of()).contains(w)) {
                err.println("unknown option " + w);
                return usage();
            }
        }
        try {
            return switch (command) {
                case "tunnel" -> words.stream().allMatch("--no-update"::equals) ? tunnel(words.isEmpty()) : usage();
                case "token" -> token(words);
                case "characters" -> characters(words);
                case "world" -> world(words);
                case "ports" -> ports(words);
                case "connection" -> connection(words);
                default -> usage();
            };
        } catch (IOException e) {
            err.println(e.getMessage());
            return 1;
        }
    }

    private int usage() {
        err.println("usage: fastrsc-cli tunnel [--no-update] | token [--regenerate] | characters"
                + " | world <character> <realm> <n|default> | ports [<realm> <port>] | connection <realm> [<character>]");
        return 2;
    }

    private int token(List<String> words) throws IOException {
        if (words.equals(List.of("--regenerate"))) {
            String t = token.regenerate();
            ClientConfigs.tokenEverywhere(cachedRelease(), places.folders(), t);
            out.println(t);
            return 0;
        }
        if (!words.isEmpty()) {
            return usage();
        }
        out.println(token.token());
        return 0;
    }

    private int characters(List<String> words) throws IOException {
        if (!words.isEmpty()) {
            return usage();
        }
        Characters c = new Characters(places.folders());
        for (String realm : c.realms()) {
            for (String name : c.names(realm)) {
                String world = c.read(name, realm);
                out.println(realm + "  " + name + (world == null ? "" : "  world=" + world));
            }
        }
        return 0;
    }

    private int world(List<String> words) throws IOException {
        if (words.size() != 3) {
            return usage();
        }
        String world = words.get(2).toLowerCase(Locale.ROOT);
        if (!world.equals(Characters.DEFAULT) && !Characters.number(world)) {
            err.println("a world is a number or default: " + words.get(2));
            return 2;
        }
        String realm = words.get(1).toLowerCase(Locale.ROOT);
        Characters c = new Characters(places.folders());
        c.write(words.get(0), realm, world);
        out.println(Places.realmFolder(realm) + "  " + words.get(0) + "  world=" + world);
        return 0;
    }

    /** The window's Custom: what a client of the user's own logs in to {@code realm}'s port with. */
    private int connection(List<String> words) {
        if (words.isEmpty() || words.size() > 2) {
            return usage();
        }
        String realm = words.get(0).toLowerCase(Locale.ROOT);
        Properties settings = settings();
        Integer port;
        try {
            port = ports(settings, api.realms()).get(realm);
        } catch (IOException e) {
            String set = settings.getProperty("port." + realm);
            port = set == null ? null : Integer.valueOf(set.strip());
        }
        if (port == null) {
            err.println("no realm " + realm);
            return 2;
        }
        var rsa = Tunnel.launcherKeys();
        out.println("host " + ClientConfigs.HOST);
        out.println("port " + port);
        if (words.size() == 2) {
            out.println("username " + words.get(1));
        }
        out.println("password " + token.token());
        out.println("rsa-exponent " + rsa.exponent());
        out.println("rsa-modulus " + rsa.modulus());
        return 0;
    }

    private int ports(List<String> words) throws IOException {
        Properties settings = settings();
        if (words.size() == 2) {
            String realm = words.get(0).toLowerCase(Locale.ROOT);
            String v = words.get(1);
            if (!v.matches("[0-9]{1,5}") || Integer.parseInt(v) < 1 || Integer.parseInt(v) > 65535) {
                err.println("a port is a number from 1 to 65535: " + v);
                return 2;
            }
            settings.setProperty("port." + realm, v);
            Files.createDirectories(places.config());
            try (Writer w = Files.newBufferedWriter(places.settingsFile(), StandardCharsets.UTF_8)) {
                settings.store(w, "fastrsc launcher: the last choices and the realms' ports");
            }
            out.println(realm + " " + v + " (from the next start)");
            return 0;
        }
        if (!words.isEmpty()) {
            return usage();
        }
        List<SiteApi.Realm> realms;
        try {
            realms = api.realms();
        } catch (IOException e) {
            err.println("The website cannot be reached (" + e.getMessage() + "): the ports set here alone");
            realms = List.of();
        }
        Map<String, Integer> ports = ports(settings, realms);
        for (String k : settings.stringPropertyNames()) {
            if (k.startsWith("port.") && !ports.containsKey(k.substring(5))) {
                ports.put(k.substring(5), Integer.parseInt(settings.getProperty(k).strip()));
            }
        }
        ports.forEach((realm, port) -> out.println(realm + " " + port));
        return 0;
    }

    /**
     * The release checked, a newer launcher run in this one's place, else signed in (a sign-in the website no longer
     * knows forgotten and made again), the ports bound and what a client connects with printed, then the ports and the
     * links held until the process is stopped: SIGTERM lets every client go, each channel closed as a client's leaving
     * closes it, then the links.
     */
    private int tunnel(boolean update) throws IOException {
        OptionalInt handedOver = checkRelease(update);
        if (handedOver.isPresent()) {
            return handedOver.getAsInt();
        }
        MachineStore store = new MachineStore(places.machineFile());
        CountDownLatch stopped = new CountDownLatch(1);
        CountDownLatch closed = new CountDownLatch(1);
        java.util.concurrent.atomic.AtomicBoolean failing = new java.util.concurrent.atomic.AtomicBoolean();
        java.util.concurrent.atomic.AtomicReference<Tunnel> opened = new java.util.concurrent.atomic.AtomicReference<>();
        // Installed before the sign-in, so a stop while it waits for one is as clean as a stop once the ports are open.
        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            stopped.countDown();
            Tunnel t = opened.get();
            if (t != null) {
                t.close();
            }
            closed.countDown();
            // A stop asked for is a clean exit: 0, not the 143 a JVM ends a SIGTERM with; a sign-out keeps its 1.
            if (!failing.get()) {
                Runtime.getRuntime().halt(0);
            }
        }, "stop"));
        Tunnel tunnel = open(store);
        if (tunnel == null) {
            failing.set(true);
            return 1;
        }
        opened.set(tunnel);
        if (stopped.getCount() == 0) {
            tunnel.close();
        }
        while (stopped.getCount() > 0) {
            try {
                if (stopped.await(5, java.util.concurrent.TimeUnit.SECONDS)) {
                    break;
                }
                tunnel.refresh();
            } catch (SiteApi.Failed e) {
                if (e.status == 401) {
                    err.println("Signed out by the website: run it again to sign in.");
                    failing.set(true);
                    store.clear();
                    tunnel.close();
                    return 1;
                }
                err.println(e.getMessage());
            } catch (IOException e) {
                err.println("The website cannot be reached: " + e.getMessage());
            } catch (InterruptedException e) {
                break;
            }
        }
        try {
            closed.await();
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        return 0;
    }

    /**
     * Signed in (a sign-in the website no longer knows forgotten and made again), the website read, the ports bound and
     * what a client connects with printed: the tunnel; null when a sign-in was stopped or no port could be bound.
     */
    Tunnel open(MachineStore store) throws IOException {
        machine = store.load(api.site.toString());
        Tunnel tunnel = new Tunnel(api, () -> machine == null ? null : machine.token(), token,
                new Characters(places.folders()), out::println, linkOptions).listenOn(bind);
        while (true) {
            if (machine == null) {
                try {
                    machine = signIn(store);
                } catch (InterruptedException e) {
                    return null;
                }
            }
            try {
                tunnel.refresh();
                break;
            } catch (SiteApi.Failed e) {
                if (e.status != 401) {
                    throw e;
                }
                out.println("Signed out by the website.");
                store.clear();
                machine = null;
            }
        }
        Map<String, String> failed = tunnel.listen(ports(settings(), tunnel.directory().realms()));
        if (tunnel.ports().isEmpty()) {
            err.println("No realm's port could be bound: " + failed);
            tunnel.close();
            return null;
        }
        connectWith(tunnel);
        return tunnel;
    }

    /**
     * Sign-ins one after another until one is approved ({@link SignIn#untilApproved}), as the window's: each code printed
     * with the page to enter it on, a lapsed or refused one replaced at once, a failure said and tried again. It waits as
     * long with no terminal, so a service's log shows the code.
     */
    private MachineStore.Machine signIn(MachineStore store) throws InterruptedException {
        MachineStore.Machine m = SignIn.untilApproved(code -> {
            MachineStore.Machine signed = SignIn.run(api, label, code, uri -> {}, Duration.ofMinutes(10));
            store.save(signed);
            return signed;
        }, c -> out.println("Sign in: open " + api.at("/link") + " and enter " + c), () -> {}, err::println, signInWait);
        out.println("Signed in.");
        return m;
    }

    /**
     * What a client connects with, once the ports are bound: each realm's address, the username, the password (the
     * machine token), the launcher's RSA key, and the folder's files that say it all.
     */
    private void connectWith(Tunnel tunnel) {
        Map<String, Integer> bound = tunnel.ports();
        Map<String, Integer> ports = new LinkedHashMap<>();
        for (SiteApi.Realm r : tunnel.directory().realms()) {
            String key = r.key().toLowerCase(Locale.ROOT);
            if (bound.containsKey(key)) {
                ports.put(key, bound.get(key));
            }
        }
        for (Map.Entry<String, Integer> e : ports.entrySet()) {
            out.println(String.format("%-14s127.0.0.1:%d", e.getKey(), e.getValue()));
        }
        var rsa = Tunnel.launcherKeys();
        java.nio.file.Path folders = places.folders();
        out.println("username      the character's name");
        out.println("password      " + token.token());
        out.println("rsa-exponent  " + rsa.exponent());
        out.println("rsa-modulus   " + rsa.modulus());
        out.println("values        " + folders.resolve(Places.LAUNCHER_FILE));
        out.println("readme        " + folders.resolve(Places.README_FILE));
    }

    /**
     * The latest release, checked and recorded as the window checks it. A newer launcher in it installed and run in this
     * one's place before anything is bound, as the window's start does: its exit status. With {@code update} false only
     * reported. A check, an install or a start that fails is said, and this launcher runs on: empty. A source
     * build ({@link Main#isSourceBuild}) only says the latest release.
     */
    private OptionalInt checkRelease(boolean update) {
        Release r;
        try {
            r = Updater.take(api, trusted, places);
        } catch (IOException | Release.Refused e) {
            err.println("No release checked: " + e.getMessage());
            return OptionalInt.empty();
        }
        if (Main.isSourceBuild(version)) {
            out.println(Updater.sourceBuildLine(r));
            return OptionalInt.empty();
        }
        String newer = Updater.updateAtStart(r, version, places.os(), places.arch());
        if (newer == null) {
            out.println("Launcher " + version + ": the latest.");
            return OptionalInt.empty();
        }
        if (!update) {
            out.println("Launcher " + newer + " is out (this is " + version + ").");
            return OptionalInt.empty();
        }
        out.println("Launcher " + newer + " is out (this is " + version + "): updating.");
        try {
            if (Updater.install(r, version, places, new Installer(api, places.clients()))) {
                OptionalInt status = successor.get();
                if (status.isPresent()) {
                    return status;
                }
            }
            err.println("Launcher " + newer + " could not be started.");
        } catch (IOException e) {
            err.println("Launcher " + newer + " could not be installed: " + e.getMessage());
        }
        return OptionalInt.empty();
    }

    /** The release taken last, verified again; null for none. */
    private Release cachedRelease() {
        try {
            byte[] manifest = Files.readAllBytes(places.releaseFile());
            String sig = Files.readString(places.data().resolve(Release.SIGNATURE), StandardCharsets.US_ASCII);
            return Release.verify(manifest, sig, trusted, Release.Seen.read(places.seenFile()));
        } catch (IOException | Release.Refused e) {
            return null;
        }
    }

    private Properties settings() {
        Properties settings = new Properties();
        if (Files.isRegularFile(places.settingsFile())) {
            try (Reader r = Files.newBufferedReader(places.settingsFile(), StandardCharsets.UTF_8)) {
                settings.load(r);
            } catch (IOException e) {
                settings.clear();
            }
        }
        return settings;
    }

    /** Each realm's port: the settings' {@code port.<realm>}, else its default. */
    static Map<String, Integer> ports(Properties settings, List<SiteApi.Realm> realms) {
        Map<String, Integer> out = new LinkedHashMap<>();
        for (Map.Entry<String, Integer> e : Tunnel.defaultPorts(realms).entrySet()) {
            int port = e.getValue();
            try {
                port = Integer.parseInt(settings.getProperty("port." + e.getKey(), String.valueOf(port)).strip());
            } catch (NumberFormatException x) {
                // the default
            }
            out.put(e.getKey(), port);
        }
        return out;
    }
}
