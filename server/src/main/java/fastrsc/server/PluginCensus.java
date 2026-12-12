package fastrsc.server;

import java.io.DataInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Enumeration;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.jar.JarEntry;
import java.util.jar.JarFile;

/**
 * The plugin classes upstream acts on as it loads a data root's {@code plugins.jar}, in load order, with
 * the triggers each implements: the reference draws one {@code plugin-order} value per class with triggers
 * at boot (reference {@code PluginHandler.java:125-126}), which decides each one's place in a trigger's
 * order, and fastrsc draws the same.
 *
 * <p>Upstream loads every top-level class of the jar in entry order ({@code PluginJarLoader.java:43-55}),
 * takes the first {@code DefaultHandler} aside, and for every other class registers a minigame and a quest
 * with the world, runs a registrar's {@code init}, and makes an instance of one whose type hierarchy
 * implements a trigger ({@code PluginHandler.java:76-133}). A class that does none of these is never made.
 * Hierarchies are read from the class files. Of the core supertypes plugins extend, only
 * {@code AbstractShop} implements triggers ({@code AbstractShop.java:12}).
 */
public final class PluginCensus {

    private static final String TRIGGERS = "com/openrsc/server/plugins/triggers/";
    private static final String DEFAULT_HANDLER = "com/openrsc/server/plugins/DefaultHandler";
    /** The core types whose classes the loader registers with the world or runs (PluginHandler.java:82-94). */
    private static final List<String> REGISTERING = List.of("com/openrsc/server/plugins/MiniGameInterface",
            "com/openrsc/server/plugins/QuestInterface", "com/openrsc/server/plugins/AbstractRegistrar");
    /** The core supertypes plugins extend that implement triggers, and theirs (AbstractShop.java:12). */
    private static final Map<String, List<String>> CORE_TRIGGER_TYPES = Map.of(
            "com/openrsc/server/plugins/AbstractShop", List.of(TRIGGERS + "OpNpcTrigger", TRIGGERS + "TalkNpcTrigger"));

    private record ClassInfo(String name, String superName, List<String> interfaces) {}

    /**
     * A plugin class the loader acts on: its binary name, the simple names of the triggers it implements
     * (none for a minigame, quest or registrar with no trigger), and whether it is a minigame, a quest or a
     * registrar.
     */
    public record Instance(String name, Set<String> triggers, boolean registers) {}

    /** A census as {@link #text} writes it, in a data root that carries it in place of its {@code plugins.jar}. */
    public static final String FILE = "plugins.census";

    private PluginCensus() {}

    /**
     * {@code instances} as text, one a line in their order: the name, whether it registers ({@code 1} or {@code 0}), and its
     * triggers joined by commas, tab-separated. {@link #parse} reads back what it was given.
     */
    public static String text(List<Instance> instances) {
        StringBuilder out = new StringBuilder();
        for (Instance i : instances) {
            out.append(i.name()).append('\t').append(i.registers() ? '1' : '0').append('\t')
                    .append(String.join(",", i.triggers())).append('\n');
        }
        return out.toString();
    }

    /** The instances of a census's {@link #text}. */
    public static List<Instance> parse(String text) {
        List<Instance> out = new ArrayList<>();
        for (String line : text.split("\n")) {
            if (line.isEmpty()) {
                continue;
            }
            String[] f = line.split("\t", -1);
            if (f.length != 3 || !(f[1].equals("0") || f[1].equals("1"))) {
                throw new IllegalArgumentException("not a census line: " + line);
            }
            Set<String> triggers = new java.util.TreeSet<>();
            if (!f[2].isEmpty()) {
                triggers.addAll(List.of(f[2].split(",")));
            }
            out.add(new Instance(f[0], triggers, f[1].equals("1")));
        }
        return out;
    }

    /** The plugin classes upstream acts on from {@code jar}, in load order; none when there is no jar. */
    public static List<Instance> instances(Path jar) throws IOException {
        if (!Files.isRegularFile(jar)) {
            return List.of();
        }
        List<ClassInfo> loaded = new ArrayList<>();
        Map<String, ClassInfo> byName = new HashMap<>();
        try (JarFile in = new JarFile(jar.toFile())) {
            for (Enumeration<JarEntry> e = in.entries(); e.hasMoreElements(); ) {
                JarEntry entry = e.nextElement();
                String name = entry.getName();
                if (!name.endsWith(".class")) {
                    continue;
                }
                try (InputStream s = in.getInputStream(entry)) {
                    ClassInfo info = read(s);
                    byName.put(info.name(), info);
                    if (!name.contains("$")) {
                        loaded.add(info);
                    }
                }
            }
        }
        List<Instance> instances = new ArrayList<>();
        boolean defaultTaken = false;
        for (ClassInfo c : loaded) {
            Set<String> types = hierarchy(c.name(), byName);
            if (!defaultTaken && types.contains(DEFAULT_HANDLER)) {
                defaultTaken = true;
                continue;
            }
            Set<String> triggers = new java.util.TreeSet<>();
            for (String t : types) {
                if (t.startsWith(TRIGGERS)) {
                    triggers.add(t.substring(TRIGGERS.length()));
                }
            }
            boolean registers = REGISTERING.stream().anyMatch(types::contains);
            if (!triggers.isEmpty() || registers) {
                instances.add(new Instance(c.name().replace('/', '.'), triggers, registers));
            }
        }
        return instances;
    }

    private static Set<String> hierarchy(String name, Map<String, ClassInfo> byName) {
        Set<String> out = new HashSet<>();
        List<String> todo = new ArrayList<>(List.of(name));
        while (!todo.isEmpty()) {
            String t = todo.removeLast();
            if (t == null || !out.add(t)) {
                continue;
            }
            ClassInfo info = byName.get(t);
            if (info != null) {
                todo.add(info.superName());
                todo.addAll(info.interfaces());
            }
            todo.addAll(CORE_TRIGGER_TYPES.getOrDefault(t, List.of()));
        }
        return out;
    }

    /** A class file's own name, superclass and interfaces (JVMS §4.1), from its constant pool. */
    private static ClassInfo read(InputStream s) throws IOException {
        DataInputStream in = new DataInputStream(s);
        in.readInt();
        in.readUnsignedShort();
        in.readUnsignedShort();
        int n = in.readUnsignedShort();
        String[] utf8 = new String[n];
        int[] classIndex = new int[n];
        for (int k = 1; k < n; k++) {
            int tag = in.readUnsignedByte();
            switch (tag) {
                case 1 -> utf8[k] = in.readUTF();
                case 3, 4 -> in.readInt();
                case 5, 6 -> {
                    in.readLong();
                    k++;
                }
                case 7 -> classIndex[k] = in.readUnsignedShort();
                case 8, 16, 19, 20 -> in.readUnsignedShort();
                case 9, 10, 11, 12, 17, 18 -> in.readInt();
                case 15 -> {
                    in.readUnsignedByte();
                    in.readUnsignedShort();
                }
                default -> throw new IOException("constant pool tag " + tag);
            }
        }
        in.readUnsignedShort();
        String self = utf8[classIndex[in.readUnsignedShort()]];
        int sup = in.readUnsignedShort();
        String superName = sup == 0 ? null : utf8[classIndex[sup]];
        int count = in.readUnsignedShort();
        List<String> interfaces = new ArrayList<>(count);
        for (int i = 0; i < count; i++) {
            interfaces.add(utf8[classIndex[in.readUnsignedShort()]]);
        }
        return new ClassInfo(self, superName, interfaces);
    }
}
