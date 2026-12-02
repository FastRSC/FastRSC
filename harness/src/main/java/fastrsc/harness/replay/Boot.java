package fastrsc.harness.replay;

import fastrsc.harness.recording.Meta;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.ZoneId;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;

/**
 * What a replay boots with (record/replay §10.8, replaying a recording): the base conf META carries,
 * written to a file of the replay's own, under META's overrides. A recording whose META carries no
 * confs boots {@code conf.base} from disk under its recorded settings, and its conf goes unchecked.
 *
 * @param conf what {@code start} is given: that file's absolute path, or {@code conf.base}
 * @param confsSha256 this boot's, from the confs and overrides it is given (§10.5); null without confs
 * @param refusal why the recording cannot boot as recorded, or null
 */
public record Boot(String conf, Map<String, String> overrides, String confsSha256, List<String> notes, String refusal) {

    /** The overrides §10.5 leaves out of {@code confsSha256}: a replay gives its own. */
    static final Set<String> UNHASHED = Set.of("boot_seed", "clock_origin", "server_port");

    /**
     * The online monitor, off for a replay's server: with {@code monitor_online} and a {@code monitor_ip} other than
     * localhost (every live conf, once {@code ::mip} names one, Admins.java:323-330), the reference probes the address on
     * a thread each tick and, once a probe has failed, holds the game thread in a loop of probes until one answers,
     * unloading every player past 10 s (Server.java:729, :799-861). A replay would touch the host's network and could
     * hang on it. No recorded byte comes of the monitor short of that unload, which no recording that replays clean has
     * had. fastrsc has no monitor and never reads the key.
     */
    public Map<String, String> started() {
        Map<String, String> o = new TreeMap<>(overrides);
        o.put("monitor_online", "false");
        return o;
    }

    /** A JVM's default zone id and locale language tag, which the calendar reads. */
    public record Place(String zone, String locale) {

        public static Place here() {
            return new Place(ZoneId.systemDefault().getId(), Locale.getDefault().toLanguageTag());
        }
    }

    public Boot {
        notes = List.copyOf(notes);
    }

    /**
     * What this boot decides of a load of the server's classes beside its jar and data root: its confs and overrides, its
     * seeds and port aside, which each start sets anew. A server keeps its skill set for its classes' life (Skill.java:85-91
     * at {@code 273e630b6}), so two boots that differ here do not share a load.
     */
    public String loadKey() {
        return confsSha256 != null ? confsSha256 : confsSha256(List.of("conf.base " + conf), overrides);
    }

    /** Whether META carried the confs, so the boot reproduces the recorded one. */
    public boolean covered() {
        return confsSha256 != null;
    }

    /**
     * A recorded conf path under a home directory that is not here, as the same path under this JVM's home when the file
     * is there: a replay on another machine, a build-pool builder say, where the recording machine's home is mirrored
     * under the builder's. Any other path as it is.
     */
    static String underThisHome(String conf) {
        if (conf == null) {
            return null;
        }
        Path p = Path.of(conf);
        if (!p.isAbsolute() || Files.exists(p) || p.getNameCount() < 3 || !p.getName(0).toString().equals("home")) {
            return conf;
        }
        Path mapped = Path.of(System.getProperty("user.home")).resolve(p.subpath(2, p.getNameCount()));
        return Files.isRegularFile(mapped) ? mapped.toString() : conf;
    }

    private static Boot refused(String why) {
        return new Boot(null, Map.of(), null, List.of(), why);
    }

    /**
     * The boot for {@code meta}, over {@code dataRoot}, in a JVM at {@code here}; writes the base conf
     * into {@code confDir}. With {@code dataCheck} off, a conf or digest that differs is a note.
     */
    public static Boot plan(Meta meta, Path dataRoot, Path confDir, boolean dataCheck, Place here) throws IOException {
        String place = placeRefusal(meta, here);
        if (place != null) {
            return refused(place);
        }
        List<String> notes = new ArrayList<>();
        List<Meta.Conf> confs = meta.confs();
        if (confs.isEmpty()) {
            Map<String, String> overrides = new TreeMap<>(meta.settings());
            overrides.put("lockstep", "true");
            overrides.put("server_port", "0");
            meta.bootSeed().ifPresentOrElse(
                    s -> overrides.put("boot_seed", Long.toString(s)), () -> notes.add("META has no boot seed"));
            meta.clockOrigin().ifPresentOrElse(
                    s -> overrides.put("clock_origin", Long.toString(s)), () -> notes.add("META has no clock origin"));
            String conf = underThisHome(meta.baseConf());
            if (!conf.equals(meta.baseConf())) {
                notes.add("conf.base " + meta.baseConf() + " is not here: booted the same path under this home, " + conf);
            }
            notes.add("META carries no confs: booted " + conf + " from disk under the recorded settings, so the conf is not covered");
            return new Boot(conf, overrides, null, notes, null);
        }
        Meta.Conf base = null;
        for (Meta.Conf c : confs) {
            if (c.name() != null && c.name().equals(meta.baseConf())) {
                base = c;
            }
        }
        if (base == null || base.text() == null) {
            return refused("META's confs have no text for conf.base " + meta.baseConf());
        }
        byte[] text = base.text().getBytes(StandardCharsets.UTF_8);
        String textSha = DataRoots.sha256Hex(text);
        if (!textSha.equals(base.sha256())) {
            return refused("META's text of " + base.name() + " hashes to " + textSha + ", not its sha256 " + base.sha256());
        }
        List<String> shas = new ArrayList<>();
        for (Meta.Conf c : confs) {
            if (c == base) {
                shas.add(textSha);
                continue;
            }
            // Read by name through the data root, as the server reads it; dataRoot.sha256 covers it.
            Path file = dataRoot.resolve(c.name());
            String sha = Files.isRegularFile(file) ? DataRoots.sha256(file) : "absent";
            if (!sha.equals(c.sha256())) {
                String problem = "the data root's " + c.name() + " hashes to " + sha + ", META's to " + c.sha256();
                if (dataCheck) {
                    return refused(problem);
                }
                notes.add(problem + ": booted anyway");
            }
            shas.add(sha);
        }
        Map<String, String> overrides = new TreeMap<>(meta.overrides());
        seeds(meta, overrides, notes);
        overrides.put("server_port", "0");
        String digest = confsSha256(shas, overrides);
        if (!digest.equals(meta.confsSha256())) {
            String problem = "this boot's confsSha256 " + digest + " is not META's " + meta.confsSha256();
            if (dataCheck) {
                return refused(problem);
            }
            notes.add(problem + ": booted anyway");
        }
        Path file = Files.createDirectories(confDir).resolve(Path.of(base.name()).getFileName().toString());
        Files.write(file, text);
        return new Boot(file.toAbsolutePath().toString(), overrides, digest, notes, null);
    }

    /** {@code boot_seed} and {@code clock_origin} from META, where the overrides lack them. */
    private static void seeds(Meta meta, Map<String, String> overrides, List<String> notes) {
        meta.bootSeed().ifPresent(s -> overrides.putIfAbsent("boot_seed", Long.toString(s)));
        meta.clockOrigin().ifPresent(s -> overrides.putIfAbsent("clock_origin", Long.toString(s)));
        if (!overrides.containsKey("boot_seed")) {
            notes.add("META has no boot seed");
        }
        if (!overrides.containsKey("clock_origin")) {
            notes.add("META has no clock origin");
        }
    }

    /**
     * §10.5: SHA-256 over each conf's lowercase hex sha256 and LF, in load order; then each override in
     * key order but {@link #UNHASHED}, as key, NUL, value, LF.
     */
    public static String confsSha256(List<String> confShas, Map<String, String> overrides) {
        StringBuilder s = new StringBuilder();
        for (String sha : confShas) {
            s.append(sha).append('\n');
        }
        for (Map.Entry<String, String> e : new TreeMap<>(overrides).entrySet()) {
            if (!UNHASHED.contains(e.getKey())) {
                s.append(e.getKey()).append('\0').append(e.getValue()).append('\n');
            }
        }
        return DataRoots.sha256Hex(s.toString().getBytes(StandardCharsets.UTF_8));
    }

    /** Why a JVM at {@code here} cannot replay {@code meta}: the calendar reads the zone, formats the locale. */
    private static String placeRefusal(Meta meta, Place here) {
        if (meta.zone() != null && !meta.zone().equals(here.zone())) {
            return "META's zone is " + meta.zone() + ", this JVM's " + here.zone() + ": run it with -Duser.timezone=" + meta.zone();
        }
        if (meta.locale() != null && !meta.locale().equals(here.locale())) {
            Locale l = Locale.forLanguageTag(meta.locale());
            return "META's locale is " + meta.locale() + ", this JVM's " + here.locale() + ": run it with -Duser.language="
                    + l.getLanguage() + (l.getCountry().isEmpty() ? "" : " -Duser.country=" + l.getCountry());
        }
        return null;
    }
}
