package fastrsc.world.reference;

import fastrsc.harness.replay.DataRoots;
import fastrsc.harness.replay.TargetServer;
import fastrsc.testing.TestInputs;
import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.Enumeration;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;

/**
 * The reference server booted from its jar on one world config, held still: lockstep with nobody
 * logged in, and host-exclusive, so no tick runs while a test reads it. Its state is reached by
 * reflection, with no reference patch.
 *
 * <p>The data root is the jar's own {@code data/}, extracted once, plus the world configs the jar
 * leaves out, copied from upstream's server directory (they are the same files at the pinned commit).
 */
public final class ReferenceWorld implements AutoCloseable {

    public static final List<String> CONFS = List.of(
            "preservation.conf", "rsccabbage.conf", "uranium.conf", "rsccoleslaw.conf", "openpk.conf", "2001scape.conf");

    private final TargetServer target;
    private final Object server;
    private final long bootMillis;

    private ReferenceWorld(TargetServer target, Object server, long bootMillis) {
        this.target = target;
        this.server = server;
        this.bootMillis = bootMillis;
    }

    /** The reference jar, {@code -Pworld.referenceJar}. */
    public static Path jar() {
        return TestInputs.file("world.referenceJar");
    }

    /** Upstream's server directory, {@code -Pworld.upstreamServer}. */
    public static Path upstreamServer() {
        return TestInputs.dir("world.upstreamServer");
    }

    /** The data root both servers load from: the reference jar's {@code data/} plus the world configs. */
    public static Path dataRoot() throws IOException {
        Path root = Path.of(System.getProperty("world.dataRoot"));
        Path jar = jar();
        String sha = DataRoots.sha256(jar);
        Path marker = root.resolve(".extracted-from");
        if (!Files.isRegularFile(marker) || !Files.readString(marker).equals(sha)) {
            extract(jar, root);
            Path upstream = upstreamServer();
            for (String conf : CONFS) {
                Path into = root.resolve(conf);
                if (!Files.exists(into)) {
                    Files.copy(upstream.resolve(conf), into);
                }
            }
            Files.writeString(marker, sha);
        }
        return root;
    }

    private static void extract(Path jar, Path root) throws IOException {
        try (JarFile in = new JarFile(jar.toFile())) {
            for (Enumeration<JarEntry> e = in.entries(); e.hasMoreElements(); ) {
                JarEntry entry = e.nextElement();
                if (!entry.getName().startsWith("data/") || entry.isDirectory()) {
                    continue;
                }
                Path out = root.resolve(entry.getName().substring("data/".length())).normalize();
                if (!out.startsWith(root)) {
                    throw new IOException("entry outside the data root: " + entry.getName());
                }
                Files.createDirectories(out.getParent());
                try (InputStream s = in.getInputStream(entry)) {
                    Files.copy(s, out, StandardCopyOption.REPLACE_EXISTING);
                }
            }
        }
    }

    /** Boots {@code conf}, with {@code overrides} laid over its settings, in a class loader of its own. */
    public static ReferenceWorld boot(String conf, Map<String, String> overrides) throws IOException {
        Path root = dataRoot();
        Path logDir = Files.createDirectories(Path.of(System.getProperty("world.logDir")));
        TargetServer target = TargetServer.load(jar(), root, logDir, "world-reference", false);
        Map<String, String> settings = new HashMap<>(overrides);
        settings.put("lockstep", "true");
        long t0 = System.nanoTime();
        target.start(conf, settings);
        long bootMillis = (System.nanoTime() - t0) / 1_000_000;
        target.hostExclusive(true);
        Object embedded = get(target, "handle");
        return new ReferenceWorld(target, get(embedded, "server"), bootMillis);
    }

    public long bootMillis() {
        return bootMillis;
    }

    public Object server() {
        return server;
    }

    public Object config() {
        return call(server, "getConfig");
    }

    public Object entityHandler() {
        return call(server, "getEntityHandler");
    }

    public Object world() {
        return call(server, "getWorld");
    }

    /** The server's own log file. */
    public String logFile() {
        return target.logFile();
    }

    @Override
    public void close() throws IOException {
        target.close();
    }

    /** A field of {@code o} by name, declared on its class or any superclass. */
    public static Object get(Object o, String name) {
        for (Class<?> c = o.getClass(); c != null; c = c.getSuperclass()) {
            try {
                Field f = c.getDeclaredField(name);
                f.setAccessible(true);
                return f.get(o);
            } catch (NoSuchFieldException e) {
                // a superclass may declare it
            } catch (IllegalAccessException e) {
                throw new IllegalStateException(e);
            }
        }
        throw new IllegalArgumentException(o.getClass().getName() + " has no field " + name);
    }

    /** A no-argument method of {@code o} by name, declared on its class or any superclass. */
    public static Object call(Object o, String name) {
        for (Class<?> c = o.getClass(); c != null; c = c.getSuperclass()) {
            try {
                Method m = c.getDeclaredMethod(name);
                m.setAccessible(true);
                return m.invoke(o);
            } catch (NoSuchMethodException e) {
                // a superclass may declare it
            } catch (IllegalAccessException e) {
                throw new IllegalStateException(e);
            } catch (InvocationTargetException e) {
                throw new IllegalStateException(name + " failed in the reference", e.getCause());
            }
        }
        throw new IllegalArgumentException(o.getClass().getName() + " has no method " + name + "()");
    }
}
