package fastrsc.harness.recording;

import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.OptionalLong;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.json.JsonMapper;
import tools.jackson.databind.node.ObjectNode;

/**
 * The META record's JSON (record/replay design §1.3), as the reference's recorder writes it. Every key
 * is read here, as a JSON Pointer, and nowhere else.
 */
public final class Meta {

    public static final JsonMapper JSON = JsonMapper.builder().build();

    static final String FORMAT = "/format";
    static final String REFERENCE_GIT = "/reference/git";
    static final String JAR_SHA256 = "/reference/jarSha256";
    static final String DATA_ROOT_SHA256 = "/dataRoot/sha256";
    static final String BASE_CONF = "/conf/base";
    static final String SETTINGS = "/settings";
    static final String CONFS = "/confs";
    static final String OVERRIDES = "/overrides";
    static final String CONFS_SHA256 = "/confsSha256";
    static final String ZONE = "/zone";
    static final String LOCALE = "/locale";
    static final String SERVER_NAME = "/serverName";
    static final String BOOT_SEED = "/bootSeed";
    static final String CLOCK_ORIGIN = "/clockOrigin";
    static final String GAME_TICK = "/gameTick";
    static final String RNG_STREAMS = "/rngStreams";
    static final String LEASE = "/lease";
    static final String LEASE_KIND = "/lease/kind";
    static final String REPLAY = "replay";

    private final ObjectNode json;

    private Meta(ObjectNode json) {
        this.json = json;
    }

    public static Meta parse(String text) {
        JsonNode node = JSON.readTree(text);
        if (!(node instanceof ObjectNode o)) {
            throw new IllegalArgumentException("META is not a JSON object");
        }
        return new Meta(o);
    }

    public static Meta empty() {
        return new Meta(JSON.createObjectNode());
    }

    public ObjectNode json() {
        return json.deepCopy();
    }

    public String text() {
        return JSON.writeValueAsString(json);
    }

    private String string(String pointer) {
        JsonNode n = json.at(pointer);
        return n == null || n.isMissingNode() || n.isNull() ? null : n.asString();
    }

    private OptionalLong number(String pointer) {
        JsonNode n = json.at(pointer);
        if (n == null || n.isMissingNode() || n.isNull()) {
            return OptionalLong.empty();
        }
        if (n.isNumber()) {
            return OptionalLong.of(n.asLong());
        }
        try {
            return OptionalLong.of(Long.parseLong(n.asString().trim()));
        } catch (NumberFormatException e) {
            return OptionalLong.empty();
        }
    }

    public String referenceSha() {
        return string(REFERENCE_GIT);
    }

    public String jarSha256() {
        return string(JAR_SHA256);
    }

    /** Where the recorded server's data root was. */
    public String dataRootPath() {
        return string("/dataRoot/path");
    }

    public String dataRootDigest() {
        return string(DATA_ROOT_SHA256);
    }

    public String baseConf() {
        return string(BASE_CONF);
    }

    public String serverKind() {
        return string(LEASE_KIND);
    }

    public String serverName() {
        return string(SERVER_NAME);
    }

    public OptionalLong bootSeed() {
        return number(BOOT_SEED);
    }

    public OptionalLong clockOrigin() {
        return number(CLOCK_ORIGIN);
    }

    public OptionalLong gameTick() {
        return number(GAME_TICK);
    }

    public OptionalLong formatVersion() {
        return number(FORMAT);
    }

    /** Format 1: the RNG streams, in the order its digests list their draws. Format 2 has none. */
    public List<String> rngStreams() {
        List<String> out = new ArrayList<>();
        JsonNode n = json.at(RNG_STREAMS);
        if (n != null && n.isArray()) {
            n.values().forEach(x -> out.add(x.asString()));
        }
        return out;
    }

    /** The full resolved settings the recorded server booted with, in key order: for reading, not booting. */
    public Map<String, String> settings() {
        return strings(SETTINGS);
    }

    /**
     * One conf the recorded server read at boot: its name as given to the reader, where it was, the
     * sha256 of its bytes, and the bytes as UTF-8.
     */
    public record Conf(String name, String path, String sha256, String text) {}

    /** Every conf the recorded server read at boot, in load order; none before META carried them. */
    public List<Conf> confs() {
        List<Conf> out = new ArrayList<>();
        JsonNode n = json.at(CONFS);
        if (n != null && n.isArray()) {
            for (JsonNode c : n.values()) {
                out.add(new Conf(text(c, "name"), text(c, "path"), text(c, "sha256"), text(c, "text")));
            }
        }
        return out;
    }

    /** The overrides laid over the confs at boot, in key order. */
    public Map<String, String> overrides() {
        return strings(OVERRIDES);
    }

    public String confsSha256() {
        return string(CONFS_SHA256);
    }

    /** The recording JVM's default zone id. */
    public String zone() {
        return string(ZONE);
    }

    /** The recording JVM's default locale, as a language tag. */
    public String locale() {
        return string(LOCALE);
    }

    private Map<String, String> strings(String pointer) {
        Map<String, String> out = new LinkedHashMap<>();
        JsonNode s = json.at(pointer);
        if (s != null && s.isObject()) {
            for (Map.Entry<String, JsonNode> e : s.properties()) {
                out.put(e.getKey(), e.getValue().isNull() ? "" : e.getValue().asString());
            }
        }
        return out;
    }

    private static String text(JsonNode n, String field) {
        JsonNode v = n.get(field);
        return v == null || v.isNull() ? null : v.asString();
    }

    /** The lease label the host gave {@code recordTo}: test, world, kind, seed, bot sha. */
    public JsonNode lease() {
        JsonNode n = json.at(LEASE);
        return n == null || !n.isObject() ? JSON.createObjectNode() : n;
    }

    public String leaseField(String key) {
        JsonNode n = lease().get(key);
        return n == null || n.isNull() ? null : n.asString();
    }

    /** Whether this file is a replay driver's output rather than a recorder's. */
    public boolean isReplayOutput() {
        return json.has(REPLAY);
    }

    /** Whether a replay driver's output carries the target's SAVED records ({@code replay.saved}). */
    public boolean replayCarriesSaved() {
        JsonNode n = json.at("/" + REPLAY + "/saved");
        return n.isBoolean() && n.booleanValue();
    }

    /** A copy with {@code replay} set: what a replay driver writes into its own output. */
    public Meta withReplay(JsonNode replay) {
        ObjectNode copy = json.deepCopy();
        copy.set(REPLAY, replay);
        return new Meta(copy);
    }

    /** One line naming the world and lease, for reports. */
    public String describe() {
        StringBuilder s = new StringBuilder();
        String world = leaseField("world");
        s.append(world != null ? world : serverKind() != null ? serverKind() : "?");
        if (serverName() != null) {
            s.append(", ").append(serverName());
        }
        String test = leaseField("test");
        if (test != null) {
            s.append(", lease \"").append(test);
            String seed = leaseField("seed");
            if (seed != null) {
                s.append(" seed=").append(seed);
            }
            s.append('"');
        }
        return s.toString();
    }
}
