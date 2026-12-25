package fastrsc.server.net;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;
import org.jspecify.annotations.Nullable;
import tools.jackson.databind.JsonNode;
import tools.jackson.databind.ObjectMapper;
import tools.jackson.databind.json.JsonMapper;
import tools.jackson.databind.node.ArrayNode;
import tools.jackson.databind.node.ObjectNode;

/**
 * Hosted bots for a demo of the bots pages, on a JVM endpoint's map links: each watched bot's parts each tick as the
 * engine hub would post them ({@link BotWatch}): its state, its turn's CPU, a chat line now and then, its variables
 * when asked, and its status and log (a kill counted every third tick, logged every fifth), to its page and its owner's
 * list; and the website's asks of kept memory ({@link MapLinks.Memory}) answered from stores held here, each edit
 * applied to the store as it is, as the engine would, a naive copy of its rules (no limits, no refs made).
 */
public final class FakeBots implements AutoCloseable {

    /** A bot of the endpoint's realm: its character, its world, its state ({@code running}, …) and why. */
    public record Bot(String name, int world, String state, String why, long characterId) {}

    /** A store's cap, as the engine's MAX_MEMORY and MAX_SHARED. */
    private static final int CAP = 64 * 1024;
    private static final String[] SAID = {"Selling lobsters 150 ea", "Anyone got a spare pickaxe?", "lol", "gz",
        "Buying iron ore", "Where is the bank?", "Nice weather"};
    private static final String[] GAME = {"You catch a lobster.", "You manage to mine some copper.",
        "You need a tinderbox to light a fire.", "You eat the shrimp.", "Your inventory is too full."};

    private final ObjectMapper mapper = JsonMapper.builder().build();
    private final BotWatch watch = new BotWatch(line -> {});
    private final List<Bot> bots;
    private final @Nullable ScheduledExecutorService timer;
    private final Random rng = new Random(11);
    private final Map<String, Long> varsAsked = new HashMap<>();
    private final Map<String, Store> stores = new HashMap<>();
    private int tick;

    private static final class Store {
        JsonNode tree;
        long version;

        Store(JsonNode tree, long version) {
            this.tree = tree;
            this.version = version;
        }
    }

    /** The bots of {@code endpoint}'s realm watched on it and its memory asks answered, from now on. */
    public FakeBots(MapEndpoint endpoint, List<Bot> bots) {
        this.bots = List.copyOf(bots);
        endpoint.maps().bots(watch);
        endpoint.memory(this::memory);
        timer = Executors.newSingleThreadScheduledExecutor();
        timer.scheduleAtFixedRate(this::tick, 640, 640, TimeUnit.MILLISECONDS);
    }

    /** The memory asks of {@code bots} answered alone ({@link #memory}): their watch is another endpoint's. */
    public FakeBots(List<Bot> bots) {
        this.bots = List.copyOf(bots);
        timer = null;
    }

    private void tick() {
        try {
            tick++;
            List<BotWatch.Part> parts = new ArrayList<>();
            for (Bot b : bots) {
                String folded = BotWatch.fold(b.name());
                if (!watch.watched(folded) && !watch.listed(folded)) {
                    continue;
                }
                long now = System.nanoTime();
                int took = watch.take(folded, now, varsAsked.getOrDefault(folded, Long.MIN_VALUE));
                boolean fresh = (took & BotWatch.FRESH) != 0;
                String vars = null;
                if ((took & BotWatch.ASK) != 0) {
                    varsAsked.put(folded, now);
                    vars = vars(b);
                }
                boolean running = b.state().equals("running");
                int state = !fresh ? 0 : switch (b.state()) {
                    case "running" -> EngineFrames.STATE_RUNNING;
                    case "faulted" -> EngineFrames.STATE_FAULTED;
                    default -> EngineFrames.STATE_STOPPED;
                };
                int turn = 0;
                long taken = 0;
                long bucket = 0;
                if (running) {
                    int r = rng.nextInt(20);
                    turn = r == 0 ? EngineFrames.TURN_SAT_OUT : r == 1 ? EngineFrames.TURN_LATE : EngineFrames.TURN_RAN;
                    taken = turn == EngineFrames.TURN_SAT_OUT ? 0 : 400 + rng.nextInt(9000);
                    bucket = 180_000 + rng.nextInt(60_000);
                }
                List<String[]> lines = new ArrayList<>();
                if (running && rng.nextInt(4) == 0) {
                    lines.add(new String[] {"game", "", GAME[rng.nextInt(GAME.length)]});
                }
                if (rng.nextInt(9) == 0) {
                    lines.add(new String[] {"public", "Zezima", SAID[rng.nextInt(SAID.length)]});
                }
                if (rng.nextInt(40) == 0) {
                    lines.add(new String[] {"pm", "Lynx", "u there?"});
                }
                String status = running && (fresh || tick % 3 == 0) ? status(tick / 3) : null;
                List<String> log = running && tick % 5 == 0 ? List.of(entry(tick)) : List.of();
                if (state == 0 && turn == 0 && lines.isEmpty() && vars == null && status == null && log.isEmpty()) {
                    continue;
                }
                parts.add(new BotWatch.Part(folded, b.world(), tick, fresh, state, fresh ? b.why() : "", turn, taken,
                        bucket, lines, vars, status, fresh, log, fresh ? "fake" : null, fresh ? TEMPLATES : null));
            }
            watch.post(parts);
        } catch (RuntimeException e) {
            System.err.println("fake bots: " + e);
        }
    }

    /** The templates of the bots' program: a status's line and a log entry's. */
    private static final String TEMPLATES = "[[\"Killed **\",\"** \",\"s\"],[\"Banked `\",\"` *lobsters*\"]]";

    /** A status of {@code kills} kills, a line of template 0, as {@link BotNotes#status} reads it. */
    private static String status(int kills) {
        return "{\"md\":true,\"lines\":[{\"t\":0,\"v\":[" + kills + ",{\"def\":\"npc\",\"id\":62,\"name\":\"Goblin\"}]}]}";
    }

    /** A log entry of tick {@code tick}, a line of template 1, as {@link BotNotes#entry} reads it. */
    private static String entry(int tick) {
        return "{\"tick\":" + tick + ",\"md\":true,\"line\":{\"t\":1,\"v\":[" + tick * 3 + "]}}";
    }

    /** A script's variables as the engine shows them: each by {@code file#name}, its value as a template shows it. */
    private String vars(Bot b) {
        ObjectNode o = mapper.createObjectNode();
        String file = "scripts/" + b.name().toLowerCase() + ".ts";
        o.put(file + "#state", tick % 30 < 20 ? "fishing" : "banking");
        o.put(file + "#caught", tick / 3);
        o.put(file + "#trips", tick / 90);
        o.put("scripts/lib/walk.ts#lastPath", "[" + (120 + tick % 7) + ", " + (648 - tick % 5) + "]");
        o.putObject(file + "#spot").put("x", 418).put("z", 486);
        o.put(file + "#target", tick % 2 == 0 ? "Fishing spot" : "null");
        return mapper.writeValueAsString(o);
    }

    // ---- kept memory ----

    /** A memory ask, answered from the stores held here. */
    public synchronized void memory(JsonNode msg, java.util.function.Consumer<String> answer) {
        ObjectNode a = mapper.createObjectNode();
        a.put("id", msg.path("id").asLong());
        String kind = msg.path("store").asString("");
        String key = msg.path("user").asLong() + ":" + kind + ":" + msg.path("world").asInt() + ":"
                + msg.path("characterId").asLong();
        Store s = stores.computeIfAbsent(key, k -> new Store(seed(kind, msg.path("character").asString("")), 0xa1));
        boolean live = kind.equals("bot") && bots.stream().anyMatch(b -> b.name().equalsIgnoreCase(
                msg.path("character").asString("")) && b.state().equals("running"));
        if (msg.has("edits")) {
            JsonNode tree = s.tree.deepCopy();
            try {
                for (JsonNode e : msg.path("edits")) {
                    tree = apply(tree, e);
                }
            } catch (IllegalArgumentException e) {
                a.put("outcome", "refused");
                a.put("why", e.getMessage());
                answer.accept(mapper.writeValueAsString(a));
                return;
            }
            if (bytes(tree) > CAP) {
                a.put("outcome", "refused");
                a.put("why", "It would take " + bytes(tree) + " bytes, past its " + CAP + ".");
                answer.accept(mapper.writeValueAsString(a));
                return;
            }
            s.tree = tree;
            s.version++;
        }
        a.put("outcome", "done");
        shown(a, s, live, kind);
        answer.accept(mapper.writeValueAsString(a));
    }

    private void shown(ObjectNode a, Store s, boolean live, String kind) {
        a.put("version", version(s.version));
        a.put("live", live);
        a.put("kept", bytes(s.tree));
        a.put("cap", CAP);
        JsonNode tree = s.tree.deepCopy();
        if (kind.equals("user")) {
            ArrayNode sizes = ((ObjectNode) tree).putArray("sizes");
            for (JsonNode item : tree.path("items")) {
                sizes.add(bytes(item.get(1)));
            }
        }
        a.set("tree", tree);
    }

    private static String version(long v) {
        return HexFormat.of().toHexDigits(v);
    }

    private int bytes(JsonNode n) {
        return mapper.writeValueAsString(n).getBytes(StandardCharsets.UTF_8).length / 3;
    }

    /** A store to start with, of its kind: a user's shared prices, a world's claims, a bot's progress. */
    private JsonNode seed(String kind, String character) {
        String json = switch (kind) {
            case "user" -> """
                    {"t":"obj","items":[
                     ["prices",{"t":"map","id":1,"items":[[{"t":"text","v":"Lobster"},{"t":"num","v":150}],
                       [{"t":"text","v":"Iron ore"},{"t":"num","v":42}],[{"t":"text","v":"Coal"},{"t":"num","v":88}]]}],
                     ["mules",{"t":"list","id":2,"items":[{"t":"text","v":"Pebble"},{"t":"text","v":"Mossy"}]}],
                     ["paused",{"t":"bool","v":false}]]}""";
            case "world" -> """
                    {"t":"obj","id":1,"items":[
                     ["claims",{"t":"map","id":2,"items":[[{"t":"text","v":"karamja-dock"},{"t":"text","v":"Wren"}],
                       [{"t":"text","v":"draynor-willows"},{"t":"text","v":"Bramble"}]]}],
                     ["rocks",{"t":"set","id":3,"items":[{"t":"num","v":7},{"t":"num","v":11},{"t":"num","v":19}]}],
                     ["hopAt",{"t":"num","v":1735}]]}""";
            default -> """
                    {"t":"obj","id":1,"items":[
                     ["trips",{"t":"num","v":%d}],
                     ["mode",{"t":"text","v":"fishing"}],
                     ["home",{"t":"obj","id":2,"items":[["x",{"t":"num","v":439}],["z",{"t":"num","v":497}],
                       ["bank",{"t":"def","kind":"npc","id":95}]]}],
                     ["seen",{"t":"set","id":3,"items":[{"t":"text","v":"Zezima"},{"t":"text","v":"Lynx"}]}],
                     ["route",{"t":"list","id":4,"items":[{"t":"obj","id":5,"items":[["x",{"t":"num","v":418}],
                       ["z",{"t":"num","v":486}]]},{"t":"obj","id":6,"items":[["x",{"t":"num","v":439}],
                       ["z",{"t":"num","v":497}]]}]}],
                     ["last",{"t":"ref","id":6}],
                     ["self",{"t":"ref","id":1}],
                     ["best",{"t":"num","v":"Infinity"}],
                     ["note",{"t":"undefined"}]]}""".formatted(character.length() * 7);
        };
        return mapper.readTree(json);
    }

    /** {@code tree} with edit {@code e} made, as the engine makes it; refused with why. */
    private JsonNode apply(JsonNode tree, JsonNode e) {
        if (e.path("clear").asBoolean(false)) {
            return mapper.readTree(tree.has("id") ? "{\"t\":\"obj\",\"id\":1,\"items\":[]}" : "{\"t\":\"obj\",\"items\":[]}");
        }
        JsonNode at = e.path("at");
        if (!at.isArray() || at.isEmpty()) {
            throw new IllegalArgumentException("An edit's at names a place.");
        }
        JsonNode node = tree;
        for (int i = 0; i < at.size() - 1; i++) {
            node = child(node, at.get(i));
        }
        JsonNode last = at.get(at.size() - 1);
        ArrayNode items = (ArrayNode) node.path("items");
        String t = node.path("t").asString("");
        if (e.has("add")) {
            JsonNode target = child(node, last);
            String tt = target.path("t").asString("");
            if (!tt.equals("list") && !tt.equals("set")) {
                throw new IllegalArgumentException("Add puts an item in a list or a Set.");
            }
            if (tt.equals("set") && find(target, mapper.createObjectNode().set("entry", e.get("add"))) >= 0) {
                return tree;
            }
            ((ArrayNode) target.path("items")).add(e.get("add"));
            return tree;
        }
        int found = find(node, last);
        if (e.path("delete").asBoolean(false)) {
            if (found < 0) {
                throw new IllegalArgumentException("Nothing at " + last + ".");
            }
            items.remove(found);
            return tree;
        }
        JsonNode value = e.get("set");
        if (value == null) {
            throw new IllegalArgumentException("An edit sets, deletes, adds or clears.");
        }
        if (t.equals("obj") || t.equals("map")) {
            ArrayNode pair = mapper.createArrayNode().add(t.equals("obj") ? mapper.getNodeFactory().stringNode(
                    last.path("key").asString()) : last.get("entry")).add(value);
            if (found >= 0) {
                items.set(found, pair);
            } else {
                items.add(pair);
            }
        } else if (t.equals("list")) {
            int index = last.path("index").asInt(-1);
            if (index == items.size()) {
                items.add(value);
            } else if (index >= 0 && index < items.size()) {
                items.set(index, value);
            } else {
                throw new IllegalArgumentException("No item " + index + ".");
            }
        } else {
            throw new IllegalArgumentException("A Set's members are added or deleted.");
        }
        return tree;
    }

    /** The node a step leads to from container {@code node}. */
    private JsonNode child(JsonNode node, JsonNode step) {
        int i = find(node, step);
        if (i < 0) {
            throw new IllegalArgumentException("Nothing at " + step + ".");
        }
        JsonNode item = node.path("items").get(i);
        String t = node.path("t").asString("");
        JsonNode c = t.equals("obj") || t.equals("map") ? item.get(1) : item;
        if (c.path("t").asString("").equals("ref")) {
            throw new IllegalArgumentException("A shared object is edited where it is first met.");
        }
        return c;
    }

    /** The index of the item step {@code step} names in container {@code node}; -1 for none. */
    private static int find(JsonNode node, JsonNode step) {
        JsonNode items = node.path("items");
        String t = node.path("t").asString("");
        for (int i = 0; i < items.size(); i++) {
            JsonNode item = items.get(i);
            boolean hit = switch (t) {
                case "obj" -> step.has("key") && item.get(0).asString().equals(step.get("key").asString());
                case "map" -> step.has("entry") && item.get(0).equals(step.get("entry"));
                case "set" -> step.has("entry") && item.equals(step.get("entry"));
                case "list" -> step.path("index").asInt(-1) == i;
                default -> false;
            };
            if (hit) {
                return i;
            }
        }
        return -1;
    }

    @Override
    public void close() {
        if (timer != null) {
            timer.shutdownNow();
        }
        watch.close();
    }
}
