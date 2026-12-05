package fastrsc.world.config;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Optional;

/**
 * The raw key/value pairs of upstream's {@code .conf} files, read with the rules of
 * {@code util/YMLReader.java}. Files are read in order into one map, so the first file to set a key
 * keeps it, except where noted below.
 *
 * <p>Per line ({@code YMLReader.java:29-82}):
 * <ul>
 *   <li>A line with a {@code #} is skipped when splitting it on {@code #} leaves fewer than two parts
 *       ({@code String.split} drops trailing empty strings, so {@code "a: b #"} is skipped whole), or
 *       when its first {@code #} comes before its first {@code :}. Otherwise the line becomes its first
 *       {@code #}-separated part that holds a {@code :}.</li>
 *   <li>The line is split on {@code :} (trailing empty parts dropped again) and each part trimmed.</li>
 *   <li>Two parts: a key and its value. A value of {@code null} in any case always replaces; any other
 *       value is kept only if the key is not set yet.</li>
 *   <li>Three parts: the key and {@code part1:part2}, always replacing ({@code db_host: localhost:3306}).</li>
 *   <li>One part, or four and more (a URL with a port), sets nothing.</li>
 * </ul>
 */
public record ConfSettings(Map<String, String> values) {

    public ConfSettings {
        values = Map.copyOf(values);
    }

    public static ConfSettings empty() {
        return new ConfSettings(Map.of());
    }

    /** These settings with {@code file}'s lines read on top. */
    public ConfSettings read(Path file) throws IOException {
        Map<String, String> settings = new HashMap<>(values);
        for (String line : Files.readAllLines(file, StandardCharsets.UTF_8)) {
            readLine(settings, line);
        }
        return new ConfSettings(settings);
    }

    /**
     * These settings with {@code overrides} replacing whatever they name, as the reference's embedded
     * boot lays them over the files.
     */
    public ConfSettings override(Map<String, String> overrides) {
        Map<String, String> settings = new HashMap<>(values);
        settings.putAll(overrides);
        return new ConfSettings(settings);
    }

    public Optional<String> get(String key) {
        return Optional.ofNullable(values.get(key));
    }

    /** The settings a server started from {@code dir} with {@code confFile} reads, and the file it names. */
    public record Loaded(ConfSettings settings, String configFile) {}

    /**
     * What {@code ServerConfiguration.initConfig} reads from the working directory {@code dir}:
     * {@code connections.conf}, then {@code local.conf} when it exists instead of {@code confFile}
     * ({@code ServerConfiguration.java:764-780}). Neither readable leaves the defaults, named
     * {@code "Default values"}.
     */
    public static Loaded forServer(Path dir, String confFile) {
        ConfSettings settings;
        try {
            settings = empty().read(dir.resolve("connections.conf"));
        } catch (IOException e) {
            // ServerConfiguration.java:381-383 terminates the server.
            throw new ConfigException("Properties file connections.conf not found, terminating server.", e);
        }
        for (String name : List.of("local.conf", confFile)) {
            try {
                return new Loaded(settings.read(dir.resolve(name)), name);
            } catch (IOException e) {
                // Unreadable, missing or not UTF-8: the next file is tried (ServerConfiguration.java:766-779).
            }
        }
        return new Loaded(settings, "Default values");
    }

    static void readLine(Map<String, String> settings, String line) {
        if (line.contains("#")) {
            if (line.split("#").length < 2) {
                return;
            }
            if (line.indexOf('#') < line.indexOf(':')) {
                return;
            }
            for (String part : line.split("#")) {
                if (part.contains(":")) {
                    line = part;
                    break;
                }
            }
        }
        String[] elems = line.split(":");
        for (int i = 0; i < elems.length; i++) {
            elems[i] = elems[i].trim();
        }
        switch (elems.length) {
            case 2 -> {
                if (elems[1].equalsIgnoreCase("null") || !settings.containsKey(elems[0])) {
                    settings.put(elems[0], elems[1]);
                }
            }
            case 3 -> settings.put(elems[0], elems[1] + ":" + elems[2]);
            default -> {
            }
        }
    }
}
