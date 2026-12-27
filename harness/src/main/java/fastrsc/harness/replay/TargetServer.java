package fastrsc.harness.replay;

import java.io.IOException;
import java.io.InputStream;
import java.io.UncheckedIOException;
import java.lang.ref.WeakReference;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.jar.JarFile;
import java.util.jar.Manifest;
import java.util.stream.Stream;

/**
 * A server under replay, loaded from its jar in a class loader of its own and driven by reflection
 * through the server contract (record/replay design §4.4), the way the bot's ITs load the reference
 * (headless-bot-java's EmbeddedServers.api). Only {@code java.*} types cross. The contract class is
 * the one the jar's manifest names in {@value #CONTRACT_ATTRIBUTE}, else the reference's
 * {@value #REFERENCE_CONTRACT}.
 *
 * <p>Calls are found by name and parameter count, and numbers are converted to the declared
 * parameter types, so an {@code int} port and a {@code long} one both bind.
 *
 * <p>One loader hosts one server at a time: {@link #start}, then {@link #stop}, then another may
 * start. {@link #close} ends what the jar leaves holding the loader, so it can be collected, but for a
 * thread-local the jar set on one of the caller's threads: that thread has to end. The loader's name
 * tells the jar's threads from others' at close, so no two live loaders share one.
 */
public final class TargetServer implements Target {

    public static final String CONTRACT_ATTRIBUTE = "Embedded-Contract";
    public static final String REFERENCE_CONTRACT = "com.openrsc.server.EmbeddedServer";

    /** One call of the contract: its number in §4.4, name and parameter count. */
    public record Call(String id, String name, int params, boolean isStatic) {}

    public static final List<Call> CONTRACT = List.of(
            new Call("C1", "init", 2, true),
            new Call("C1", "start", 2, true),
            new Call("C2", "port", 0, false),
            new Call("C3", "hostExclusive", 1, false),
            new Call("C3", "tickOnce", 1, false),
            new Call("C4", "awaitAccepted", 2, false),
            new Call("C4", "wroteOn", 2, false),
            new Call("C4", "closedOn", 1, false),
            new Call("C6", "initDigest", 0, false),
            new Call("C6", "digest", 0, false),
            new Call("C6", "dump", 0, false),
            new Call("C7", "seed", 1, false));

    /** C8: {@code stop()}, or the reference's {@code close()}. */
    private static final List<String> STOP = List.of("stop", "close");

    /**
     * Boots one at a time: sqlite-jdbc extracts and loads its native library once per class loader, and
     * two loaders doing so at once fail ("No native library found").
     */
    static final Object BOOT = new Object();

    /**
     * Log4j's shutdown hook and its JMX beans would each hold a dropped loader. The hook has nothing
     * to flush: the embedded config writes every line through (log4j2-embedded.xml).
     */
    static final Map<String, String> LOG4J = Map.of("log4j.shutdownHookEnabled", "false", "log4j2.disable.jmx", "true");

    /** How long {@link #close} waits for the jar's interrupted threads to end. */
    private static final long LEFTOVER_WAIT_MS = 5_000;

    static final AtomicInteger LOADED = new AtomicInteger();
    private static final AtomicInteger CLOSED_COUNT = new AtomicInteger();
    private static final Set<WeakReference<URLClassLoader>> CLOSED = ConcurrentHashMap.newKeySet();

    /**
     * A thread running the jar's code that {@link #close} found and interrupted.
     *
     * @param frame the innermost frame of the jar's code, as it stood before the interrupt
     */
    public record Leftover(String thread, boolean virtual, String frame, boolean ended) {}

    private final URLClassLoader loader;
    private final Class<?> api;
    private Object handle;
    private boolean closed;
    /** A server another contract booted and stops: a world of a deployment. */
    private final boolean attached;
    private final List<Leftover> leftovers = new ArrayList<>();

    private TargetServer(URLClassLoader loader, Class<?> api) {
        this.loader = loader;
        this.api = api;
        this.attached = false;
    }

    private TargetServer(URLClassLoader loader, Object handle) {
        this.loader = loader;
        this.api = handle.getClass();
        this.handle = handle;
        this.attached = true;
    }

    /**
     * A server already running under the server contract, booted by another contract of the jar in {@code loader} (a
     * deployment's world), which also stops it: {@link #start}, {@link #stop} and {@link #close} leave it alone.
     */
    public static TargetServer attached(URLClassLoader loader, Object handle) {
        List<String> missing = new ArrayList<>(missing(handle.getClass()));
        missing.removeIf(m -> m.startsWith("C1 "));
        if (!missing.isEmpty()) {
            throw new IllegalStateException(handle.getClass().getName() + " lacks the server contract calls " + missing);
        }
        return new TargetServer(loader, handle);
    }

    /**
     * The owner of a loader that holds another contract's servers (a deployment's): no server of its own, and
     * {@link #close} ends what the jar leaves holding the loader, as for any target.
     */
    static TargetServer owner(URLClassLoader loader, Class<?> api) {
        return new TargetServer(loader, api);
    }

    /** Whether the server was booted elsewhere and runs already ({@link #attached}). */
    @Override
    public boolean attached() {
        return attached;
    }

    ClassLoader loader() {
        return loader;
    }

    /** How many targets this JVM has loaded and not closed. */
    public static int openLoaders() {
        return LOADED.get() - CLOSED_COUNT.get();
    }

    /** How many closed targets' loaders the collector has not freed yet: after a full GC, the ones something still reaches. */
    public static int closedLoadersInMemory() {
        CLOSED.removeIf(r -> r.get() == null);
        return CLOSED.size();
    }

    /**
     * Loads {@code jar} in a fresh class loader and points the server at {@code dataRoot}. Fails when the
     * jar lacks any call of the contract.
     */
    public static TargetServer load(Path jar, Path dataRoot, Path logDir, String loaderName) throws IOException {
        return load(jar, dataRoot, logDir, loaderName, true);
    }

    /** {@link #load}; with {@code strict} off, a jar missing calls loads, and only those calls fail. */
    public static TargetServer load(Path jar, Path dataRoot, Path logDir, String loaderName, boolean strict) throws IOException {
        Objects.requireNonNull(loaderName, "loaderName");
        LOG4J.forEach(System::setProperty);
        String contract = contractClass(jar);
        URLClassLoader loader = new URLClassLoader(loaderName, new URL[] {jar.toUri().toURL()}, ClassLoader.getPlatformClassLoader());
        try {
            Class<?> api = loader.loadClass(contract);
            List<String> missing = missing(api);
            if (strict && !missing.isEmpty()) {
                throw new IllegalStateException(jar + " lacks the server contract calls " + missing);
            }
            TargetServer t = new TargetServer(loader, api);
            t.invoke(null, "init", dataRoot.toString(), logDir.toString());
            LOADED.incrementAndGet();
            return t;
        } catch (ClassNotFoundException e) {
            throw new IllegalStateException(jar + " has no " + contract, e);
        }
    }

    /** The contract class {@code jar} declares in its manifest, or {@value #REFERENCE_CONTRACT}. */
    public static String contractClass(Path jar) throws IOException {
        try (JarFile f = new JarFile(jar.toFile(), false)) {
            Manifest m = f.getManifest();
            String name = m == null ? null : m.getMainAttributes().getValue(CONTRACT_ATTRIBUTE);
            return name == null || name.isBlank() ? REFERENCE_CONTRACT : name.trim();
        }
    }

    /** The contract calls this target lacks. */
    public List<String> missing() {
        return missing(api);
    }

    /** The contract calls {@code api} lacks, as "C4 awaitAccepted/2". */
    public static List<String> missing(Class<?> api) {
        List<String> out = new ArrayList<>();
        for (Call c : CONTRACT) {
            if (find(api, c.name(), c.params(), c.isStatic()) == null) {
                out.add(c.id() + " " + c.name() + "/" + c.params());
            }
        }
        if (STOP.stream().noneMatch(n -> find(api, n, 0, false) != null)) {
            out.add("C8 stop/0");
        }
        return out;
    }

    private static Method find(Class<?> api, String name, int params, boolean isStatic) {
        for (Method m : api.getMethods()) {
            if (m.getName().equals(name) && m.getParameterCount() == params && Modifier.isStatic(m.getModifiers()) == isStatic) {
                return m;
            }
        }
        return null;
    }

    private Object invoke(Object target, String name, Object... args) {
        Method m = find(api, name, args.length, target == null);
        if (m == null) {
            throw new IllegalStateException("the target has no " + name + "/" + args.length);
        }
        Class<?>[] types = m.getParameterTypes();
        Object[] converted = new Object[args.length];
        for (int i = 0; i < args.length; i++) {
            converted[i] = convert(args[i], types[i]);
        }
        try {
            return m.invoke(target, converted);
        } catch (InvocationTargetException e) {
            Throwable cause = e.getCause();
            if (cause instanceof RuntimeException re) {
                throw re;
            }
            throw new TargetException(name + " failed in the target: " + Failures.chain(cause), cause);
        } catch (IllegalAccessException e) {
            throw new IllegalStateException(e);
        }
    }

    private static Object convert(Object v, Class<?> type) {
        if (v instanceof Number n) {
            if (type == int.class || type == Integer.class) {
                return Math.toIntExact(n.longValue());
            }
            if (type == long.class || type == Long.class) {
                return n.longValue();
            }
        }
        return v;
    }

    /** A checked failure inside the target, carried out unchecked. */
    public static final class TargetException extends RuntimeException {
        private static final long serialVersionUID = 1L;

        TargetException(String message, Throwable cause) {
            super(message, cause);
        }
    }

    @Override
    public void start(String baseConf, Map<String, String> overrides) {
        if (attached) {
            throw new IllegalStateException("an attached server runs already: its deployment booted it");
        }
        if (handle != null) {
            throw new IllegalStateException("a server is running in this loader; stop() it first");
        }
        synchronized (BOOT) {
            handle = invoke(null, "start", baseConf, overrides);
        }
    }

    @Override
    public int port() {
        return ((Number) invoke(handle, "port")).intValue();
    }

    @Override
    public void hostExclusive(boolean on) {
        invoke(handle, "hostExclusive", on);
    }

    @Override
    public boolean tickOnce(long timeoutMs) {
        return (Boolean) invoke(handle, "tickOnce", timeoutMs);
    }

    /** The ordinal the server gave the connection from {@code clientPort}; negative on timeout. */
    @Override
    public int awaitAccepted(int clientPort, long timeoutMs) {
        return ((Number) invoke(handle, "awaitAccepted", clientPort, timeoutMs)).intValue();
    }

    /**
     * Returns once every connection {@link #awaitAccepted} has answered for is queued for the pass between ticks that
     * admits it. The reference answers from inside the accept's {@code channelActive}, which marks the connection
     * accepted ({@code LockstepGate.accepted}) before it queues it ({@code LockstepPreLogin.accepted}; reference
     * RSCConnectionHandler.channelActive): a tick asked for in between admits it, and decides its session id, a tick
     * late. The accept runs on one of the server's worker event loops (Server.java:497 at 273e630b6), so this waits until
     * each of them has run a task given it now. A target without them has nothing to wait for: fastrsc queues an accept
     * for its game thread before it answers for it (SocketTransport.accepted).
     */
    @Override
    public void awaitAcceptsQueued(long timeoutMs) {
        Iterable<?> loops = workerLoops();
        if (loops == null) {
            return;
        }
        for (Object loop : loops) {
            try {
                ((ExecutorService) loop).submit(() -> {}).get(timeoutMs, TimeUnit.MILLISECONDS);
            } catch (InterruptedException | ExecutionException | TimeoutException e) {
                throw new IllegalStateException("an I/O thread of the target did not come round to a task in " + timeoutMs + " ms", e);
            }
        }
    }

    /** The reference's worker event loops ({@code EmbeddedServer.server}, {@code Server.workerGroup}), or null for none. */
    private Iterable<?> workerLoops() {
        Object loops = null;
        try {
            Object server = field(handle, "server");
            loops = server == null ? null : field(server, "workerGroup");
        } catch (ReflectiveOperationException e) {
            // not the reference's layout
        }
        if (loops instanceof Iterable<?> it) {
            return it;
        }
        if (api.getName().equals(REFERENCE_CONTRACT)) {
            throw new IllegalStateException(REFERENCE_CONTRACT + " keeps no worker event loops where the reference does"
                    + " (EmbeddedServer.server, Server.workerGroup)");
        }
        return null;
    }

    private static Object field(Object o, String name) throws ReflectiveOperationException {
        for (Class<?> c = o.getClass(); c != null; c = c.getSuperclass()) {
            try {
                Field f = c.getDeclaredField(name);
                f.setAccessible(true);
                return f.get(o);
            } catch (NoSuchFieldException e) {
                // a superclass may declare it
            }
        }
        throw new NoSuchFieldException(o.getClass().getName() + "." + name);
    }

    @Override
    public void wroteOn(int clientPort, long totalBytes) {
        invoke(handle, "wroteOn", clientPort, totalBytes);
    }

    @Override
    public void closedOn(int clientPort) {
        invoke(handle, "closedOn", clientPort);
    }

    /** Keeps a digest of every tick from now on. */
    @Override
    public void initDigest() {
        invoke(handle, "initDigest");
    }

    /** The digest of the last finished tick, or of the world as it stands when none has finished. */
    @Override
    public byte[] digest() {
        return (byte[]) invoke(handle, "digest");
    }

    @Override
    public String dump() {
        return (String) invoke(handle, "dump");
    }

    @Override
    public void seed(long seed) {
        invoke(handle, "seed", seed);
    }

    /** Whether the target has the optional C6 call {@code saved() → byte[]}. */
    @Override
    public boolean hasSaved() {
        Method m = find(api, "saved", 0, false);
        return m != null && m.getReturnType() == byte[].class;
    }

    /**
     * Every player online saved, then every saved character's digest: a uvarint count, then per
     * character a SAVED record's payload ({@link fastrsc.harness.rrec.RecordCodec#parseSaved}).
     */
    @Override
    public byte[] saved() {
        return (byte[]) invoke(handle, "saved");
    }

    /** Whether the target has {@code name} with {@code params} parameters, on a running server. */
    boolean has(String name, int params) {
        return find(api, name, params, false) != null;
    }

    /** The server's own log file, when the target says. */
    @Override
    public String logFile() {
        return find(api, "logFile", 0, false) == null || handle == null ? null : (String) invoke(handle, "logFile");
    }

    /**
     * The connection's outbound offsets as the last tick started and ended, and whether the server asked to close it
     * ({@code fences(int) → long[3]}, a fastrsc call a host recording its own fences needs).
     */
    @Override
    public long[] fences(int clientPort) {
        return (long[]) invoke(handle, "fences", clientPort);
    }

    /**
     * Opens a link to the world as the hosted engine's, in memory: its accept ordinal ({@code engineOpen() → int}, a fastrsc
     * call).
     */
    public int engineOpen() {
        return (int) invoke(handle, "engineOpen");
    }

    /** The engine's bytes on link {@code ordinal}, handed to the world before this returns. */
    public void engineWrite(int ordinal, byte[] bytes) {
        invoke(handle, "engineWrite", ordinal, bytes);
    }

    /** What the world wrote on link {@code ordinal} since the last read; null once it closed the link and all was read. */
    public byte[] engineRead(int ordinal) {
        return (byte[]) invoke(handle, "engineRead", ordinal);
    }

    public void engineClose(int ordinal) {
        invoke(handle, "engineClose", ordinal);
    }

    /** Link {@code ordinal}'s fences of the last finished tick, as {@link #fences} gives a connection's. */
    public long[] engineFences(int ordinal) {
        return (long[]) invoke(handle, "engineFences", ordinal);
    }

    /** The engine's {@code frame} on link {@code ordinal}'s wire, by the server's codec ({@code engineEncode}). */
    public byte[] engineEncode(int ordinal, byte[] frame) {
        return (byte[]) invoke(handle, "engineEncode", ordinal, frame);
    }

    /** The world's bytes of link {@code ordinal}'s wire as the frames they carry ({@code engineDecode}). */
    public byte[] engineDecode(int ordinal, byte[] bytes) {
        return (byte[]) invoke(handle, "engineDecode", ordinal, bytes);
    }

    /** From the next tick on, the hosted engine's feed and each player's view kept for {@link #engineFeedRead}. */
    public void engineFeedDump() {
        invoke(handle, "engineFeedDump");
    }

    /** What the target kept since the last call: the ticks' WORLD sections and views (GameServer.engineFeedRead). */
    public byte[] engineFeedRead() {
        return (byte[]) invoke(handle, "engineFeedRead");
    }

    /** Opens a launcher link in memory (bot-transport §6.5): its accept ordinal ({@code linkOpen() → int}). */
    @Override
    public int linkOpen() {
        return (int) invoke(handle, "linkOpen");
    }

    /** The client's bytes on link {@code ordinal}, handed to the world before this returns. */
    @Override
    public void linkWrite(int ordinal, byte[] bytes) {
        invoke(handle, "linkWrite", ordinal, bytes);
    }

    /** What the server wrote on link {@code ordinal} since the last call; null once it ended and all was read. */
    @Override
    public byte[] linkRead(int ordinal) {
        return (byte[]) invoke(handle, "linkRead", ordinal);
    }

    @Override
    public void linkClose(int ordinal) {
        invoke(handle, "linkClose", ordinal);
    }

    /** Link {@code ordinal}'s fences of the last finished tick. */
    @Override
    public long[] linkFences(int ordinal) {
        return (long[]) invoke(handle, "linkFences", ordinal);
    }

    /** Keeps {@code token} as a launcher's session token of {@code username}'s user. */
    @Override
    public boolean linkToken(String username, String token) {
        return (boolean) invoke(handle, "linkToken", username, token);
    }

    /** Keeps {@code token} as a hosted bot's token for {@code username}'s character. */
    public boolean hostedToken(String username, String token) {
        return (boolean) invoke(handle, "hostedToken", username, token);
    }

    /** The relabel replay's in-memory link (docs/hosted-engine.md §4), taking no accept ordinal: its number. */
    public int engineRelabelOpen() {
        return (int) invoke(handle, "engineRelabelOpen");
    }

    /**
     * The next accept ordinal, taken now for seat {@code seat} of link {@code link}: its OPEN gets it, or, where
     * {@code socketLogin}, the seat is accepted now and logs in with its recorded socket's login packet.
     */
    public int engineRelabelSeat(int link, int seat, boolean socketLogin) {
        return (int) invoke(handle, "engineRelabelSeat", link, seat, socketLogin);
    }

    /** The login packet a seat's OPEN makes on the target's world, framed as the custom client frames it. */
    public byte[] engineSeatLogin(String username, String token) {
        return (byte[]) invoke(handle, "engineSeatLogin", username, token);
    }

    /** A recorded custom client's packet for a seat, read as its command when handled; false where the seat dropped it. */
    public boolean engineRelabel(int link, int seat, int opcode, byte[] payload) {
        return (boolean) invoke(handle, "engineRelabel", link, seat, opcode, payload);
    }

    /** The relabelled packets no command read into since the last call: {@code tick player opcode why}. */
    public String[] engineRelabelMisses() {
        return (String[]) invoke(handle, "engineRelabelMisses");
    }

    /** The facts a seat's player is told of {@code frames}: a custom client's packets where {@code custom}, else records. */
    public String[] engineFacts(byte[] frames, boolean custom) {
        return (String[]) invoke(handle, "engineFacts", frames, custom);
    }

    /** Stops the running server, if any; the loader can then host another. */
    @Override
    public void stop() {
        if (attached) {
            return;
        }
        if (handle == null) {
            return;
        }
        Object h = handle;
        handle = null;
        for (String name : STOP) {
            if (find(api, name, 0, false) != null) {
                invoke(h, name);
                return;
            }
        }
    }

    /**
     * Stops the server and lets the loader go. The loader is not closed: that closes the jar files its
     * resource streams opened, which the JDK's URL cache shares with every loader of the same jar, and
     * a boot extracting sqlite-jdbc's native library from the jar meanwhile fails ("No native library
     * found"). Once unreachable, the loader's own jar file is closed by the collector.
     */
    @Override
    public void close() {
        if (closed || attached) {
            return;
        }
        closed = true;
        try {
            stop();
        } finally {
            try {
                endLeftoverThreads();
            } finally {
                try {
                    deregisterDrivers();
                } finally {
                    endJarThreads();
                    CLOSED_COUNT.incrementAndGet();
                    CLOSED.add(new WeakReference<>(loader));
                }
            }
        }
    }

    /** The threads {@link #close} found still running the jar's code; empty before it. */
    @Override
    public List<Leftover> leftovers() {
        return List.copyOf(leftovers);
    }

    /**
     * Interrupts every thread still running the jar's code, platform or virtual, and waits for them:
     * one that lives on keeps the loader. A virtual thread parked for good does too, though nothing of
     * the jar's reaches it: the JVM's root thread container holds every virtual thread started outside
     * a container while it is alive ({@code jdk.trackAllThreads}, on by default).
     */
    private void endJarThreads() {
        Map<Thread, StackTraceElement> found = new LinkedHashMap<>();
        Set<Thread> all = new LinkedHashSet<>(Thread.getAllStackTraces().keySet());
        all.addAll(trackedThreads());
        all.remove(Thread.currentThread());
        for (Thread t : all) {
            StackTraceElement frame = jarFrame(t);
            if (frame != null || t.getContextClassLoader() == loader) {
                found.put(t, frame);
            }
        }
        found.keySet().forEach(Thread::interrupt);
        long deadline = System.nanoTime() + LEFTOVER_WAIT_MS * 1_000_000;
        for (Map.Entry<Thread, StackTraceElement> e : found.entrySet()) {
            Thread t = e.getKey();
            try {
                t.join(Duration.ofNanos(Math.max(1, deadline - System.nanoTime())));
            } catch (InterruptedException ie) {
                Thread.currentThread().interrupt();
            }
            StackTraceElement f = e.getValue();
            String frame = f == null ? "(no frame of the jar's)"
                    : f.getClassName() + "." + f.getMethodName() + "(" + f.getFileName() + ":" + f.getLineNumber() + ")";
            leftovers.add(new Leftover(t.getName(), t.isVirtual(), frame, !t.isAlive()));
        }
    }

    /** The innermost frame of {@code t} in a class of the jar's loader, or null. */
    private StackTraceElement jarFrame(Thread t) {
        String name = loader.getName();
        for (StackTraceElement f : t.getStackTrace()) {
            if (name.equals(f.getClassLoaderName())) {
                return f;
            }
        }
        return null;
    }

    /**
     * Every thread in the JVM's thread containers, virtual ones among them, which
     * {@link Thread#getAllStackTraces} leaves out. The containers are {@code jdk.internal.vm}'s, which
     * rrec exports to the harness as it does to the target (harness/build.gradle.kts).
     */
    private static List<Thread> trackedThreads() {
        try {
            Class<?> container = Class.forName("jdk.internal.vm.ThreadContainer");
            Method threads = container.getMethod("threads");
            Method children = container.getMethod("children");
            List<Thread> out = new ArrayList<>();
            Deque<Object> todo = new ArrayDeque<>();
            todo.push(Class.forName("jdk.internal.vm.ThreadContainers").getMethod("root").invoke(null));
            while (!todo.isEmpty()) {
                Object c = todo.pop();
                try (Stream<?> s = (Stream<?>) threads.invoke(c)) {
                    s.forEach(t -> out.add((Thread) t));
                }
                try (Stream<?> s = (Stream<?>) children.invoke(c)) {
                    s.forEach(todo::push);
                }
            }
            return out;
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException("the harness cannot list the JVM's virtual threads to end the target's:"
                    + " run it with --add-exports java.base/jdk.internal.vm=ALL-UNNAMED", e);
        }
    }

    /** Runs {@link DriverRelease} in a child of the loader. */
    private void deregisterDrivers() {
        byte[] code;
        try (InputStream in = TargetServer.class.getResourceAsStream("DriverRelease.class")) {
            if (in == null) {
                throw new IllegalStateException("the harness has no DriverRelease class");
            }
            code = in.readAllBytes();
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
        try {
            Class<?> c = new ChildLoader(loader).define(code);
            ((Runnable) c.getConstructor().newInstance()).run();
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    private static final class ChildLoader extends ClassLoader {

        ChildLoader(ClassLoader parent) {
            super(parent);
        }

        Class<?> define(byte[] code) {
            return defineClass(null, code, 0, code.length);
        }
    }

    /**
     * Ends the threads the jar leaves running past {@code stop()}, which would keep the loader alive as
     * their context class loader: MySQL Connector/J's connection cleanup thread, started when its
     * driver class loads.
     */
    private void endLeftoverThreads() {
        boolean mysql = Thread.getAllStackTraces().keySet().stream()
                .anyMatch(t -> t.getContextClassLoader() == loader && t.getName().equals("mysql-cj-abandoned-connection-cleanup"));
        if (!mysql) {
            return;
        }
        try {
            // checkedShutdown would want the caller's context class loader to be the jar's.
            Class.forName("com.mysql.cj.jdbc.AbandonedConnectionCleanupThread", false, loader)
                    .getMethod("uncheckedShutdown")
                    .invoke(null);
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException("could not end the MySQL cleanup thread", e);
        }
    }
}
