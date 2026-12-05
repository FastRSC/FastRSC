package fastrsc.harness.replay;

import java.io.IOException;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.jar.JarFile;
import java.util.jar.Manifest;

/**
 * Several worlds of one deployment under replay or recording (record/replay §10.11): the deployment jar loaded in a
 * class loader of its own, driven by reflection through the deployment contract the manifest names in
 * {@value #CONTRACT_ATTRIBUTE}, each world under the server contract as an {@link TargetServer#attached} target. Only
 * {@code java.*} types cross.
 */
public final class DeploymentTarget implements AutoCloseable {

    public static final String CONTRACT_ATTRIBUTE = "Deployment-Contract";

    private final URLClassLoader loader;
    private final Class<?> api;
    private final TargetServer owner;
    private Object handle;
    private boolean closed;

    private DeploymentTarget(URLClassLoader loader, Class<?> api) {
        this.loader = loader;
        this.api = api;
        this.owner = TargetServer.owner(loader, api);
    }

    /** Loads {@code jar} in a fresh class loader and points its worlds at {@code dataRoot}. */
    public static DeploymentTarget load(Path jar, Path dataRoot, Path logDir, String loaderName) throws IOException {
        Objects.requireNonNull(loaderName, "loaderName");
        TargetServer.LOG4J.forEach(System::setProperty);
        String contract;
        try (JarFile f = new JarFile(jar.toFile(), false)) {
            Manifest m = f.getManifest();
            contract = m == null ? null : m.getMainAttributes().getValue(CONTRACT_ATTRIBUTE);
        }
        if (contract == null || contract.isBlank()) {
            throw new IllegalStateException(jar + " names no " + CONTRACT_ATTRIBUTE + " in its manifest: not a deployment jar");
        }
        URLClassLoader loader = new URLClassLoader(loaderName, new URL[] {jar.toUri().toURL()}, ClassLoader.getPlatformClassLoader());
        try {
            DeploymentTarget t = new DeploymentTarget(loader, loader.loadClass(contract.trim()));
            t.invoke(null, "init", dataRoot.toString(), logDir.toString());
            TargetServer.LOADED.incrementAndGet();
            return t;
        } catch (ClassNotFoundException e) {
            throw new IllegalStateException(jar + " has no " + contract, e);
        }
    }

    private Object invoke(Object target, String name, Object... args) {
        Method found = null;
        for (Method m : api.getMethods()) {
            if (m.getName().equals(name) && m.getParameterCount() == args.length && Modifier.isStatic(m.getModifiers()) == (target == null)) {
                found = m;
            }
        }
        if (found == null) {
            throw new IllegalStateException("the deployment contract has no " + name + "/" + args.length);
        }
        try {
            return found.invoke(target, args);
        } catch (InvocationTargetException e) {
            Throwable cause = e.getCause();
            if (cause instanceof RuntimeException re) {
                throw re;
            }
            throw new TargetServer.TargetException(name + " failed in the deployment: " + Failures.chain(cause), cause);
        } catch (IllegalAccessException e) {
            throw new IllegalStateException(e);
        }
    }

    /** Boots every world the spec names (the contract's keys), in number order. */
    public void start(Map<String, String> spec) {
        if (handle != null) {
            throw new IllegalStateException("a deployment runs in this loader");
        }
        synchronized (TargetServer.BOOT) {
            handle = invoke(null, "start", Map.copyOf(spec));
        }
    }

    /** The worlds' numbers, in step order. */
    public int[] worlds() {
        return (int[]) invoke(handle, "worlds");
    }

    /** World {@code number}, under the server contract. */
    public TargetServer world(int number) {
        return TargetServer.attached(loader, invoke(handle, "world", number));
    }

    /** The bus's step; per world in step order, what it posted since the last ({@code PostedTap} encoding). */
    @SuppressWarnings("unchecked")
    public List<byte[]> exchange() {
        return new ArrayList<>((List<byte[]>) invoke(handle, "exchange"));
    }

    /** The deployment's rows, by table: JSON of each table's row count and SHA-256. */
    public String rows() {
        return (String) invoke(handle, "rows");
    }

    /** Stops every world, with its final saves; the loader stays until {@link #close}. */
    public void stop() {
        if (handle == null) {
            return;
        }
        Object h = handle;
        handle = null;
        invoke(h, "close");
    }

    /** The threads the jar left running, which {@link #close} found and interrupted. */
    public List<TargetServer.Leftover> leftovers() {
        return owner.leftovers();
    }

    @Override
    public void close() {
        if (closed) {
            return;
        }
        closed = true;
        try {
            stop();
        } finally {
            owner.close();
        }
    }
}
