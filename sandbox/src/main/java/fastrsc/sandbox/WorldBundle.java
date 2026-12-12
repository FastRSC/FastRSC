package fastrsc.sandbox;

import fastrsc.server.PluginCensus;
import fastrsc.server.login.RsaKeyTool;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.GeneralSecurityException;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.time.Duration;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.SortedMap;
import java.util.SortedSet;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.stream.Stream;
import jdk.jfr.Recording;
import jdk.jfr.consumer.RecordedEvent;
import jdk.jfr.consumer.RecordingFile;

/**
 * A world's data bundle ({@link Bundle}): the files of a data root a world reads as it boots a conf, the conf, and an RSA
 * key pair, and an empty {@value #CONNECTIONS}. Its {@value #PLUGINS}, which a world reads only for the census of its classes
 * ({@code PluginCensus}), goes as that census, {@code plugins.census}, which the sandbox's platform reads in its place. What it reads is traced (the flight recorder's file reads) as a world boots the conf on the JVM; what it lists
 * rather than reads, the fonts its sleep words count ({@code UnpaintedSleepWords}), is added whole. A bundle that leaves
 * the machine carries a key pair made for it alone, never a realm's.
 */
public final class WorldBundle {

    /** The directories a world lists, under its data root: each file in them goes in the bundle. */
    static final List<String> LISTED = List.of("conf/server/fonts");

    /** The key pair, which a bundle carries of its own. */
    static final List<String> KEYS = List.of("client.pem", "server.pem");

    /**
     * A realm's database, TLS and Discord settings, its secrets among them, which a world in a bundle has no use for: a
     * bundle's is empty.
     */
    static final String CONNECTIONS = "connections.conf";

    /** The data root's plugin classes, of which a bundle carries the census. */
    static final String PLUGINS = "plugins.jar";

    private WorldBundle() {}

    /**
     * The files of {@code dataRoot}, by path under it, that a world reads booting {@code conf} with {@code overrides}, and
     * those in the directories it lists; not its keys, {@value #CONNECTIONS} or {@value #PLUGINS}.
     */
    public static SortedSet<String> files(Path dataRoot, String conf, Map<String, String> overrides) throws IOException {
        Path root = dataRoot.toAbsolutePath().normalize();
        Path scratch = Files.createTempDirectory("world-bundle-trace");
        // A world boots a data root's image once a JVM (GameServer.IMAGES, by path): a path of its own reads it afresh.
        Path alias = Files.createSymbolicLink(scratch.resolve("root"), root);
        Path dump = scratch.resolve("reads.jfr");
        SortedSet<String> out = new TreeSet<>();
        try {
            try (Recording r = new Recording()) {
                r.enable("jdk.FileRead").withThreshold(Duration.ZERO).withoutStackTrace();
                r.start();
                try (Sandbox s = Sandbox.boot(alias, conf, overrides, Files.createDirectories(scratch.resolve("logs")))) {
                    s.tick();
                } catch (InterruptedException e) {
                    Thread.currentThread().interrupt();
                    throw new IOException(e);
                }
                r.stop();
                r.dump(dump);
            }
            for (RecordedEvent e : RecordingFile.readAllEvents(dump)) {
                if (!e.getEventType().getName().equals("jdk.FileRead")) {
                    continue;
                }
                String p = e.getString("path");
                if (p == null) {
                    continue;
                }
                Path f = Path.of(p).toAbsolutePath().normalize();
                if (f.startsWith(alias)) {
                    out.add(alias.relativize(f).toString().replace(f.getFileSystem().getSeparator(), "/"));
                }
            }
            for (String d : LISTED) {
                Path dir = root.resolve(d);
                if (Files.isDirectory(dir)) {
                    try (Stream<Path> files = Files.list(dir)) {
                        files.filter(Files::isRegularFile).forEach(f -> out.add(d + "/" + f.getFileName()));
                    }
                }
            }
        } finally {
            try (Stream<Path> left = Files.walk(scratch)) {
                for (Path p : left.sorted((a, b) -> b.getNameCount() - a.getNameCount()).toList()) {
                    Files.delete(p);
                }
            }
        }
        out.removeAll(KEYS);
        out.remove(CONNECTIONS);
        out.remove(PLUGINS);
        return out;
    }

    /**
     * {@code files} of {@code dataRoot}, an empty {@value #CONNECTIONS}, the census of its {@value #PLUGINS}, and {@code more}
     * by path; a path in both is {@code more}'s.
     */
    public static byte[] of(Path dataRoot, SortedSet<String> files, Map<String, byte[]> more) throws IOException {
        SortedMap<String, byte[]> all = new TreeMap<>();
        for (String f : files) {
            all.put(f, Files.readAllBytes(dataRoot.resolve(f)));
        }
        all.put(CONNECTIONS, new byte[0]);
        all.put(PluginCensus.FILE, PluginCensus.text(PluginCensus.instances(dataRoot.resolve(PLUGINS))).getBytes(StandardCharsets.UTF_8));
        all.putAll(more);
        return Bundle.pack(all);
    }

    /** The bundle's name: {@code world-} and the first 16 hex digits of its SHA-256. */
    public static String name(byte[] bundle) {
        try {
            return "world-" + HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(bundle)).substring(0, 16) + ".bundle";
        } catch (GeneralSecurityException e) {
            throw new IllegalStateException(e);
        }
    }

    /**
     * {@code <data root> <out dir> <conf>...}: the bundle of the files a world reads booting each conf named, the confs, and
     * a key pair made here for it alone, written as {@code <out dir>/world-<hash>.bundle} in place of any bundle there;
     * prints its path and what it holds.
     */
    public static void main(String[] args) throws Exception {
        if (args.length < 3) {
            throw new IllegalArgumentException("usage: <data root> <out dir> <conf>...");
        }
        Path root = Path.of(args[0]);
        if (!Files.isDirectory(root)) {
            throw new IllegalArgumentException("no data root at " + root);
        }
        Path out = Files.createDirectories(Path.of(args[1]));
        SortedSet<String> files = new TreeSet<>();
        Map<String, byte[]> more = new TreeMap<>();
        for (int i = 2; i < args.length; i++) {
            files.addAll(files(root, args[i], Map.of("lockstep", "true")));
            more.put(args[i], Files.readAllBytes(root.resolve(args[i])));
        }
        files.removeAll(more.keySet());
        // The pair is drawn from the bundle's own files, so the same files make the same bundle: a realm's bake, named by
        // the hash of its files, stays the same bake when it is made again. A bundle's keys are no secret: it is served
        // whole.
        SecureRandom draw = SecureRandom.getInstance("SHA1PRNG");
        draw.setSeed(MessageDigest.getInstance("SHA-256").digest(of(root, files, more)));
        Path keys = Files.createTempDirectory("world-bundle-keys");
        try {
            RsaKeyTool.generate(keys.resolve("pair"), RsaKeyTool.BITS, draw);
            for (String f : KEYS) {
                more.put(f, Files.readAllBytes(keys.resolve("pair").resolve(f)));
            }
        } finally {
            for (String f : KEYS) {
                Files.deleteIfExists(keys.resolve("pair").resolve(f));
            }
            Files.deleteIfExists(keys.resolve("pair"));
            Files.deleteIfExists(keys);
        }
        byte[] bundle = of(root, files, more);
        try (var old = Files.newDirectoryStream(out, "world-*.bundle")) {
            for (Path p : old) {
                Files.delete(p);
            }
        }
        Path file = out.resolve(name(bundle));
        Files.write(file, bundle);
        SortedSet<String> held = new TreeSet<>(files);
        held.add(CONNECTIONS);
        held.add(PluginCensus.FILE);
        held.addAll(more.keySet());
        System.out.println(file + ": " + held.size() + " files, " + bundle.length + " B");
        held.forEach(f -> System.out.println("  " + f));
    }
}
