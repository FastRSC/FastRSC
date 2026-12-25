package fastrsc.web;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStreamReader;
import java.net.InetSocketAddress;
import java.net.URISyntaxException;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.TimeUnit;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.jspecify.annotations.Nullable;

/**
 * rust/web's website ({@code fastrsc-web <web.properties>}) as a process, in place of {@link WebMain} where {@code
 * -Dfastrsc.web.rustSite=<the binary>} names it: on the fixture's settings file, so on the same database, bakes and
 * data root, with the jar's resources ({@code fastrsc/web/…}: the pages, icons, {@code staff-api.yaml}, the frame) the
 * ones this JVM's classpath serves Java's from, linked as {@code resources/} beside a link of the binary in a folder
 * of this JVM's ({@code -Dfastrsc.web.rustSiteDir}, else the temporary folder), where the binary reads them. Its log
 * goes to the test's output, each line marked; its port, and the admin API's, are read from it. With {@code
 * -Dfastrsc.web.rustSiteProbe=<the binary>}, rust/web's example {@code fastrsc-web-probe}, the website with {@link
 * Probe} beside its own routes, serves the tests that start the website with it.
 */
final class RustSite implements WebFixture.Site {

    /** The Rust site's binary; none, the fixture starts Java's. */
    static final String BINARY = "fastrsc.web.rustSite";
    /** The Rust site with {@link Probe}'s route; none, a test that adds it runs on Java's site alone. */
    static final String PROBE = "fastrsc.web.rustSiteProbe";
    /** Where the binary is laid out beside the resources. */
    static final String LAYOUT = "fastrsc.web.rustSiteDir";

    private static final Pattern SERVES = Pattern.compile(" - the website serves http://[^:]+:(\\d+)/map");
    private static final Pattern ADMIN = Pattern.compile(" - the admin API listens on [^/]*/(.+):(\\d+)$");
    private static final long START_MS = 60_000;
    private static final Map<String, Path> EXECUTABLES = new HashMap<>();

    private final Process process;
    private final List<String> lines = new ArrayList<>();
    private int port = -1;
    private @Nullable InetSocketAddress admin;

    static boolean on() {
        String b = System.getProperty(BINARY);
        return b != null && !b.isBlank();
    }

    /** Whether the Rust site with {@link Probe}'s route is given. */
    static boolean probe() {
        String b = System.getProperty(PROBE);
        return b != null && !b.isBlank();
    }

    /**
     * Starts the site on {@code settings}, with {@link Probe}'s route where {@code probe}, and waits for it to serve, or
     * fails with what it wrote.
     */
    RustSite(Path settings, boolean probe) throws Exception {
        process = new ProcessBuilder(executable(probe ? PROBE : BINARY).toString(), settings.toString())
                .redirectErrorStream(true)
                .start();
        Thread.ofPlatform().daemon().name("rust site log").start(this::read);
        long end = System.nanoTime() + TimeUnit.MILLISECONDS.toNanos(START_MS);
        synchronized (this) {
            while (port < 0 && process.isAlive() && System.nanoTime() < end) {
                wait(100);
            }
            if (port < 0) {
                process.destroyForcibly().waitFor();
                throw new IllegalStateException("the Rust site did not start (" + (process.isAlive() ? "timed out"
                        : "exit " + process.exitValue()) + "):\n" + String.join("\n", lines));
            }
        }
    }

    private void read() {
        try (BufferedReader r = new BufferedReader(new InputStreamReader(process.getInputStream(), StandardCharsets.UTF_8))) {
            for (String line; (line = r.readLine()) != null; ) {
                System.out.println("[rust site] " + line);
                synchronized (this) {
                    lines.add(line);
                    Matcher m = SERVES.matcher(line);
                    if (m.find()) {
                        port = Integer.parseInt(m.group(1));
                    }
                    Matcher a = ADMIN.matcher(line);
                    if (a.find()) {
                        admin = new InetSocketAddress(a.group(1), Integer.parseInt(a.group(2)));
                    }
                    notifyAll();
                }
            }
        } catch (IOException e) {
            // the process ended
        }
    }

    @Override
    public synchronized int port() {
        return port;
    }

    @Override
    public synchronized @Nullable InetSocketAddress admin() {
        return admin;
    }

    /** Stops it as the deployment does, at SIGTERM; killed if it has not ended in 20 s. */
    @Override
    public void close() {
        process.destroy();
        try {
            if (!process.waitFor(20, TimeUnit.SECONDS)) {
                process.destroyForcibly().waitFor();
            }
        } catch (InterruptedException e) {
            process.destroyForcibly();
            Thread.currentThread().interrupt();
        }
    }

    /** The binary the property {@code property} names laid out beside the resources, once a JVM. */
    private static synchronized Path executable(String property) throws IOException, URISyntaxException {
        Path executable = EXECUTABLES.get(property);
        if (executable != null) {
            return executable;
        }
        Path binary = Path.of(System.getProperty(property)).toAbsolutePath();
        if (!Files.isRegularFile(binary)) {
            throw new IllegalStateException("no Rust site at -D" + property + "=" + binary);
        }
        URL yaml = RustSite.class.getClassLoader().getResource("fastrsc/web/staff-api.yaml");
        if (yaml == null || !yaml.getProtocol().equals("file")) {
            throw new IllegalStateException("the website's resources are not a folder on the classpath: " + yaml);
        }
        Path resources = Path.of(yaml.toURI()).getParent().getParent().getParent();
        String layout = System.getProperty(LAYOUT);
        Path parent = Files.createDirectories(Path.of(layout == null || layout.isBlank()
                ? System.getProperty("java.io.tmpdir") : layout));
        Path dir = Files.createTempDirectory(parent, "site");
        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            try (var walk = Files.walk(dir)) {
                for (Path p : walk.sorted(Comparator.reverseOrder()).toList()) {
                    Files.deleteIfExists(p);
                }
            } catch (IOException e) {
                // the JVM exits anyway
            }
        }));
        Path exe = dir.resolve(binary.getFileName());
        try {
            Files.createLink(exe, binary);
        } catch (IOException | UnsupportedOperationException e) {
            Files.copy(binary, exe, StandardCopyOption.COPY_ATTRIBUTES);
        }
        Files.createSymbolicLink(dir.resolve("resources"), resources);
        EXECUTABLES.put(property, exe);
        return exe;
    }
}
