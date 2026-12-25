package fastrsc.web;

import fastrsc.backbone.Database;
import fastrsc.backbone.admin.Accounts;
import fastrsc.backbone.admin.Operator;
import fastrsc.backbone.admin.Users;
import fastrsc.backbone.testing.TestPostgres;
import fastrsc.web.map.MapService;
import fastrsc.web.map.MapSettings;
import java.nio.file.Files;
import java.nio.file.Path;
import java.sql.Connection;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;
import openrsc.mapbake.BakedTree;

/**
 * The home page over a scratch database with something to show, for a look at it in a browser: two realms of real bakes,
 * the database's realms named as the map's, their worlds fed by {@code e2e/fakes.py} (one a port, started apart) and
 * served on a JVM endpoint of map links a realm ({@link FakeWorlds});
 * a Discord login ({@link FakeProvider}), whose authorization page grants as {@link E2eHost#PLAYER}; that player's user, the Discord login linked, holding {@code
 * --accounts} accounts with a character in each realm, some online, each with a session in the login history; and a few
 * other players for the hiscores. The user has script files and hosted bots on many of those characters, in each state
 * and realm, one of them {@code Bystander}, whom the fake worlds show; each realm's endpoint watches its bots and answers the
 * website's memory asks ({@link FakeBots}); {@code --staff <group>} puts that player in a staff group, for the staff pages.
 * Runs until stopped.
 *
 * <pre>
 * java --enable-native-access=ALL-UNNAMED -cp "$(cat web/build/e2e/classpath.txt)" fastrsc.web.HomeDemoHost --dir &lt;dir&gt;
 *     --realm radium=&lt;bake dir&gt;=1:48381,2:48382 --realm kimchi=&lt;bake dir&gt;=1001:48391 [--accounts 75] [--listen 48371]
 *     [--conf kimchi=&lt;a realm's conf&gt;] [--site "site.realm.kimchi.label = Custom content"] [--staff Admin]
 * </pre>
 */
final class HomeDemoHost {

    private static final String[] NAMES = {"Mossy", "Pebble", "Bramble", "Tinder", "Quill", "Fennel", "Sorrel", "Juniper",
        "Thistle", "Clover", "Cobble", "Marrow", "Ember", "Wisp", "Nettle", "Rook", "Sable", "Tansy", "Hazel", "Corvid"};
    private static final int[] WORN = {75, 81, 398, 401, 402, 404, 795, 119, 122, 130, 85, 120, 123, 131, 86, 117, 206, 128,
        70, 183, 197, 16, 1370};

    private record RealmArg(String key, Path bake, Map<Integer, Integer> worlds) {}

    private HomeDemoHost() {}

    public static void main(String[] args) throws Exception {
        try {
            run(args);
        } catch (Exception e) {
            e.printStackTrace();
            // The scratch database and the website hold threads that outlive a failed start.
            System.exit(1);
        }
    }

    private static void run(String[] args) throws Exception {
        Path dir = null;
        int listen = 48371;
        int count = 75;
        List<RealmArg> realms = new ArrayList<>();
        Map<String, Path> confs = new LinkedHashMap<>();
        List<String> siteLines = new ArrayList<>();
        String staffGroup = null;
        for (int i = 0; i + 1 < args.length; i += 2) {
            switch (args[i]) {
                case "--dir" -> dir = Files.createDirectories(Path.of(args[i + 1]).toAbsolutePath());
                case "--listen" -> listen = Integer.parseInt(args[i + 1]);
                case "--accounts" -> count = Integer.parseInt(args[i + 1]);
                case "--realm" -> {
                    String[] p = args[i + 1].split("=", 3);
                    Map<Integer, Integer> worlds = new LinkedHashMap<>();
                    for (String w : p[2].split(",")) {
                        String[] wp = w.split(":");
                        worlds.put(Integer.parseInt(wp[0]), Integer.parseInt(wp[1]));
                    }
                    realms.add(new RealmArg(p[0], Path.of(p[1]).toAbsolutePath(), worlds));
                }
                case "--conf" -> {
                    String[] p = args[i + 1].split("=", 2);
                    confs.put(p[0], Path.of(p[1]).toAbsolutePath());
                }
                case "--site" -> siteLines.add(args[i + 1]);
                case "--staff" -> staffGroup = args[i + 1];
                default -> throw new IllegalArgumentException("unknown argument " + args[i]);
            }
        }
        if (dir == null || realms.isEmpty()) {
            throw new IllegalArgumentException("--dir and a --realm are required");
        }

        Database.Config db = TestPostgres.scratch("home demo");
        Path root = Files.createDirectories(dir.resolve("root"));
        Files.writeString(root.resolve("connections.conf"), "");
        Files.writeString(root.resolve("empty.conf"), "");
        java.util.concurrent.atomic.AtomicReference<Operator> keys = new java.util.concurrent.atomic.AtomicReference<>();
        FakeWorlds links = new FakeWorlds(id -> keys.get().deployment().mapTokenSecret(id));
        for (RealmArg r : realms) {
            for (Map.Entry<Integer, Integer> w : r.worlds().entrySet()) {
                links.endpoint(r.key() + "-1", r.key()).read(w.getKey(),
                        java.net.URI.create("http://127.0.0.1:" + w.getValue() + "/"));
            }
        }
        Files.writeString(dir.resolve("discord-secret"), FakeProvider.SECRET + "\n");
        List<String> deployment = new ArrayList<>(List.of("database.user = " + TestPostgres.USER, "database.pool = 2",
                "realms = " + String.join(", ", realms.stream().map(RealmArg::key).toList()), "admin.scratch = scratch"));
        List<String> map = new ArrayList<>(List.of("map.listen = 127.0.0.1:" + listen, "map.link_origin = " + links.origin(),
                "map.realms = " + String.join(", ", realms.stream().map(RealmArg::key).toList()),
                "map.session_cookie = " + WebFixture.COOKIE));
        for (RealmArg r : realms) {
            int first = r.worlds().keySet().iterator().next();
            Path conf = confs.get(r.key());
            deployment.addAll(List.of("world." + first + ".name = " + first, "world." + first + ".realm = " + r.key(),
                    "world." + first + ".data_root = root", "world." + first + ".conf = " + (conf == null ? "empty.conf" : conf)));
            map.add("map.realm." + r.key() + ".name = " + Character.toUpperCase(r.key().charAt(0)) + r.key().substring(1));
            map.add("map.realm." + r.key() + ".bake_dir = " + r.bake());
            map.add("map.realm." + r.key() + ".worlds = " + String.join(", ",
                    r.worlds().keySet().stream().map(String::valueOf).toList()));
        }
        Path operatorProperties = dir.resolve("operator.properties");
        Files.writeString(operatorProperties, "database.url = " + db.url() + "\n" + String.join("\n", deployment) + "\n");
        FakeProvider provider = new FakeProvider();
        int port = listen;
        List<String> site = new ArrayList<>(provider.settings("discord-secret"));
        site.replaceAll(s -> s.startsWith("site.public_url") ? "site.public_url = http://127.0.0.1:" + port : s);
        site.addAll(siteLines);
        Path webProperties = dir.resolve("web.properties");
        Files.writeString(webProperties, "database.url = " + db.url() + "\n" + String.join("\n", deployment) + "\n"
                + String.join("\n", map) + "\n" + String.join("\n", site) + "\n");

        Operator operator = Operator.open(operatorProperties, Files.createDirectories(dir.resolve("operator-scratch")));
        keys.set(operator);
        Accounts accounts = operator.accounts();
        Users users = accounts.users();
        accounts.create(E2eHost.PLAYER, WebFixture.PASSWORD, "0.0.0.0");
        if (staffGroup != null) {
            accounts.setGroup(E2eHost.PLAYER, staffGroup, false);
        }
        long user;
        try (Connection c = operator.deployment().db().connection()) {
            user = one(c, "SELECT user_id FROM accounts WHERE username = '" + E2eHost.PLAYER + "'");
            c.commit();
        }
        users.link(null, user, "discord", "100000000000000001", false);
        provider.offer(E2eHost.PLAYER, "100000000000000001");
        try (Connection c = operator.deployment().db().connection(); Statement s = c.createStatement()) {
            s.execute("UPDATE user_logins SET username = 'wren', display_name = 'Wren' WHERE user_id = " + user);
            c.commit();
        }
        Random rng = new Random(7);
        List<String> mine = new ArrayList<>(List.of(E2eHost.PLAYER));
        for (int i = 1; i < count; i++) {
            String name = NAMES[i % NAMES.length] + (i / NAMES.length == 0 ? "" : String.valueOf(i / NAMES.length + 1));
            accounts.create(name, WebFixture.PASSWORD, "0.0.0.0");
            users.give(name, user);
            mine.add(name);
        }
        // The fake worlds' own player: its bot's page follows it on the map.
        accounts.create("Bystander", WebFixture.PASSWORD, "0.0.0.0");
        users.give("Bystander", user);
        mine.add("Bystander");
        accounts.create("Newcomer", WebFixture.PASSWORD, "0.0.0.0");
        users.give("Newcomer", user);
        List<String> others = List.of("Zezima", "Lynx", "Durial321", "Rabbit", "Kittyfox");
        for (String name : others) {
            accounts.create(name, WebFixture.PASSWORD, "0.0.0.0");
        }
        long now = System.currentTimeMillis();
        try (Connection c = operator.deployment().db().connection()) {
            Map<String, Integer> realmIds = new LinkedHashMap<>();
            for (RealmArg r : realms) {
                realmIds.put(r.key(), (int) one(c, "SELECT id FROM realms WHERE name = '" + r.key() + "'"));
                for (int w : r.worlds().keySet()) {
                    try (Statement s = c.createStatement()) {
                        s.execute("INSERT INTO worlds (number, realm, name, instance, up, heartbeat, booted_at, link) VALUES (" + w
                                + ", " + realmIds.get(r.key()) + ", '" + w + "', 1, true, now(), now(), '" + r.key() + "-1')"
                                + " ON CONFLICT (number) DO UPDATE SET up = true, instance = 1, heartbeat = now(),"
                                + " link = excluded.link");
                    }
                }
            }
            int seq = 0;
            for (String name : mine) {
                for (RealmArg r : realms) {
                    boolean online = rng.nextInt(9) == 0;
                    int world = new ArrayList<>(r.worlds().keySet()).get(rng.nextInt(r.worlds().size()));
                    long seen = now - (long) (Math.pow(rng.nextDouble(), 3) * 30 * 86_400_000L);
                    seq = character(c, name, r.key(), realmIds.get(r.key()), r.key().equals("kimchi") ? 20 : 18, 1 + rng.nextInt(85), rng,
                            world, online, seen, user, seq);
                }
            }
            for (String name : others) {
                for (RealmArg r : realms) {
                    seq = character(c, name, r.key(), realmIds.get(r.key()), r.key().equals("kimchi") ? 20 : 18, 85 + rng.nextInt(14), rng,
                            r.worlds().keySet().iterator().next(), false, now - 3_600_000, null, seq);
                }
            }
            c.commit();
        }

        List<AutoCloseable> fakeBots = hosted(accounts, operator, user, mine, realms, links, rng);

        ScheduledExecutorService beat = Executors.newSingleThreadScheduledExecutor();
        beat.scheduleAtFixedRate(() -> {
            try (Connection c = operator.deployment().db().connection(); Statement s = c.createStatement()) {
                s.execute("UPDATE worlds SET heartbeat = now()");
                c.commit();
            } catch (Exception e) {
                System.err.println("home demo: heartbeat: " + e);
            }
        }, 5, 5, TimeUnit.SECONDS);

        WebSettings s = WebSettings.load(webProperties);
        List<MapService.RealmData> data = new ArrayList<>();
        for (MapSettings.Realm r : s.map().realms()) {
            data.add(new MapService.RealmData(r, BakedTree.open(r.bakeDir())));
        }
        List<AutoCloseable> open = new ArrayList<>(List.of(WebMain.start(s, data, List.of()), beat::shutdownNow, operator,
                provider));
        open.addAll(fakeBots);
        CountDownLatch stopped = new CountDownLatch(1);
        Runtime.getRuntime().addShutdownHook(new Thread(() -> {
            for (AutoCloseable c : open) {
                try {
                    c.close();
                } catch (Exception e) {
                    // stopping anyway
                }
            }
            stopped.countDown();
        }));
        System.out.println("home demo ready: http://127.0.0.1:" + listen + "/; " + E2eHost.PLAYER + ", signed in with Discord,"
                + " holds " + mine.size() + " accounts");
        stopped.await();
    }

    /** The user's script files: a few scripts, a library, a declaration, and one stuck at an earlier bot API. */
    private static final Map<String, String> SCRIPTS = new LinkedHashMap<>();

    static {
        SCRIPTS.put("scripts/fisher.ts", """
                import {walkTo} from "./lib/walk";

                export default function* fisher() {
                    while (true) {
                        if (bot.inventory.full) yield* walkTo(bot.bank);
                        else yield bot.npc("Fishing spot")?.op("Lure");
                    }
                }
                """);
        SCRIPTS.put("scripts/miner.ts", """
                export default function* miner() {
                    for (;;) yield bot.object("Rocks")?.op("Mine");
                }
                """);
        SCRIPTS.put("scripts/woodcutter.ts", """
                export default function* woodcutter() {
                    for (;;) yield bot.object("Willow")?.op("Chop");
                }
                """);
        SCRIPTS.put("scripts/trader.ts", """
                export default function* trader() {
                    bot.userMemory.prices ??= new Map();
                    for (;;) yield bot.wait(10);
                }
                """);
        SCRIPTS.put("scripts/old-cooker.ts", """
                export default function* cooker() {
                    for (;;) yield bot.cook();
                }
                """);
        SCRIPTS.put("scripts/lib/walk.ts", """
                export function* walkTo(to) {
                    yield bot.walk(to);
                }
                """);
        SCRIPTS.put("scripts/types.d.ts", "declare const bot: any;\n");
    }

    /** Why the demo's faulted bots stopped, as their realms' JVMs word it ({@code EngineLinks.Status#reason}). */
    private static final String[] FAULTS = {"Script error: TypeError: cannot read 'op' of undefined\n    at fisher (scripts/fisher.ts:6:48)",
        "Out of CPU: a loop that never ends?", "Script error: RangeError: call stack too deep\n    at walkTo (scripts/lib/walk.ts:2:15)"};

    /** Why the demo's stopped bots stopped, none for a stop their owner asked for. */
    private static final String[] STOPS = {"", "", "Login refused: character in use", "Logged out: idle", "Login refused: banned"};

    /**
     * The user's script files, and a hosted bot on most of their characters, in each state; {@code Bystander}'s running on
     * its realm's first world. Each realm's endpoint watches its bots and answers memory asks ({@link FakeBots}).
     */
    private static List<AutoCloseable> hosted(Accounts accounts, Operator operator, long user, List<String> mine,
            List<RealmArg> realms, FakeWorlds links, Random rng) throws Exception {
        Map<String, Long> versions = new LinkedHashMap<>();
        for (Map.Entry<String, String> f : SCRIPTS.entrySet()) {
            versions.put(f.getKey(), accounts.scripts().write(user, f.getKey(), f.getValue(), 0,
                    fastrsc.backbone.admin.HostedBots.API).version());
        }
        accounts.scripts().stuck(user, accounts.scripts().read(user, "scripts/old-cooker.ts"),
                "Stuck at bot API version 2: bot.cook() takes the food to cook (scripts/old-cooker.ts:2:21)");
        List<String> entries = List.of("scripts/fisher.ts", "scripts/miner.ts", "scripts/woodcutter.ts", "scripts/trader.ts",
                "scripts/old-cooker.ts");
        String[] states = {"running", "running", "running", "stopped", "stopped", "faulted", "starting"};
        for (RealmArg r : realms) {
            List<Integer> worlds = new ArrayList<>(r.worlds().keySet());
            for (String name : mine) {
                boolean owner = name.equals("Bystander");
                if (!owner && rng.nextInt(10) < 3) {
                    continue;
                }
                String entry = owner ? "scripts/fisher.ts" : entries.get(rng.nextInt(entries.size()));
                int world = owner ? worlds.getFirst() : worlds.get(rng.nextInt(worlds.size()));
                Map<String, Long> files = new LinkedHashMap<>(Map.of(entry, versions.get(entry)));
                Map<String, String> sources = new LinkedHashMap<>(Map.of(entry, SCRIPTS.get(entry)));
                if (entry.equals("scripts/fisher.ts")) {
                    files.put("scripts/lib/walk.ts", versions.get("scripts/lib/walk.ts"));
                    sources.put("scripts/lib/walk.ts", SCRIPTS.get("scripts/lib/walk.ts"));
                }
                accounts.hosted().assign(user, r.key(), name, world, entry, new fastrsc.backbone.admin.HostedBots.Compiled(
                        "{}", new byte[32], 0, files, sources), "");
                String state = owner ? "running" : states[rng.nextInt(states.length)];
                try (Connection c = operator.deployment().db().connection();
                        PreparedStatement p = c.prepareStatement("UPDATE hosted_bots h SET desired = ?, state = ?, reason = ?,"
                                + " generation = ?, state_at = now() - make_interval(mins => ?) FROM characters ch"
                                + " JOIN accounts a ON a.id = ch.account_id JOIN realms re ON re.id = ch.realm"
                                + " WHERE h.character_id = ch.id AND a.username = ? AND re.name = ?")) {
                    p.setString(1, state.equals("stopped") || state.equals("faulted") ? "stopped" : "running");
                    p.setString(2, state);
                    p.setString(3, state.equals("faulted") ? FAULTS[rng.nextInt(FAULTS.length)]
                            : state.equals("stopped") ? STOPS[rng.nextInt(STOPS.length)]
                            : state.equals("starting") ? "Engine unavailable" : "");
                    p.setLong(4, 1 + rng.nextInt(state.equals("running") ? 40 : 6));
                    p.setInt(5, rng.nextInt(600));
                    p.setString(6, name);
                    p.setString(7, r.key());
                    p.executeUpdate();
                    c.commit();
                }
            }
        }
        // The miner's file changed since its bots were assigned: they run what it held then.
        accounts.scripts().write(user, "scripts/miner.ts", SCRIPTS.get("scripts/miner.ts") + "// faster\n",
                versions.get("scripts/miner.ts"), fastrsc.backbone.admin.HostedBots.API);
        List<AutoCloseable> out = new ArrayList<>();
        for (RealmArg r : realms) {
            List<fastrsc.server.net.FakeBots.Bot> bots = new ArrayList<>();
            try (Connection c = operator.deployment().db().connection();
                    PreparedStatement p = c.prepareStatement("SELECT a.username, h.world, h.state, h.reason, h.character_id"
                            + " FROM hosted_bots h JOIN characters ch ON ch.id = h.character_id JOIN accounts a ON a.id = ch.account_id"
                            + " JOIN realms re ON re.id = h.realm WHERE re.name = ?")) {
                p.setString(1, r.key());
                try (ResultSet rs = p.executeQuery()) {
                    while (rs.next()) {
                        bots.add(new fastrsc.server.net.FakeBots.Bot(rs.getString(1), rs.getInt(2), rs.getString(3),
                                rs.getString(4), rs.getLong(5)));
                    }
                }
                c.commit();
            }
            out.add(new fastrsc.server.net.FakeBots(links.endpoint(r.key() + "-1", r.key()), bots));
        }
        return out;
    }

    /** The experience a level takes, as the client's table counts it (mudclient.java experienceArray). */
    private static long experience(int level) {
        long points = 0;
        for (int l = 1; l < level; l++) {
            points += (long) Math.floor(l + 300 * Math.pow(2, l / 7.0));
        }
        return points / 4;
    }

    static long one(Connection c, String sql) throws Exception {
        try (Statement s = c.createStatement(); ResultSet rs = s.executeQuery(sql)) {
            rs.next();
            return rs.getLong(1);
        }
    }

    /**
     * A character of {@code account} in the realm: its skills about {@code level}, some of {@link #WORN} worn, about
     * Lumbridge, held by {@code world} while {@code online}, and a session of it there in the history, ended at {@code seen}
     * unless online.
     */
    static int character(Connection c, String account, String realmKey, int realm, int skills, int level, Random rng, int world,
            boolean online, long seen, Long user, int seq) throws Exception {
        Integer[] cur = new Integer[skills];
        Integer[] max = new Integer[skills];
        Long[] xp = new Long[skills];
        int total = 0;
        for (int i = 0; i < skills; i++) {
            max[i] = Math.clamp(level + rng.nextInt(21) - 10, i == 3 ? 10 : 1, 99);
            cur[i] = max[i];
            xp[i] = 4 * experience(max[i]) + rng.nextInt(400);
            total += max[i];
        }
        int wornCount = level < 10 ? rng.nextInt(2) : 2 + rng.nextInt(4);
        Integer[] eq = new Integer[wornCount];
        Integer[] eqSlot = new Integer[wornCount];
        Integer[] eqAmount = new Integer[wornCount];
        Boolean[] eqNoted = new Boolean[wornCount];
        for (int i = 0; i < wornCount; i++) {
            eq[i] = WORN[rng.nextInt(WORN.length)];
            eqSlot[i] = i;
            eqAmount[i] = 1;
            eqNoted[i] = false;
        }
        int[] carried = {10, 373, 373, 373, 33, 31, 32, 34, 75, 166};
        int invCount = 3 + rng.nextInt(carried.length - 3);
        Integer[] inv = new Integer[invCount];
        Integer[] invAmount = new Integer[invCount];
        Boolean[] invFalse = new Boolean[invCount];
        for (int i = 0; i < invCount; i++) {
            inv[i] = carried[i];
            invAmount[i] = carried[i] == 10 ? 1 + rng.nextInt(250_000) : carried[i] >= 31 && carried[i] <= 34 ? 1 + rng.nextInt(900) : 1;
            invFalse[i] = false;
        }
        int combat = fastrsc.server.view.ViewUpdater.combatLevel(java.util.Arrays.stream(max).mapToInt(Integer::intValue).toArray(), 7);
        Integer iron = realmKey.equals("kimchi") && rng.nextInt(7) == 0 ? 1 + rng.nextInt(3) : null;
        Integer[] killNpc = {477, 291, 290, 201, 202, 6, 3, 114};
        Integer[] killCount = new Integer[killNpc.length];
        int npcKills = 0;
        for (int i = 0; i < killNpc.length; i++) {
            killCount[i] = level > 60 || killNpc[i] < 200 ? rng.nextInt(level * 4 + 1) : 0;
            npcKills += killCount[i];
        }
        int x = 100 + rng.nextInt(200);
        int y = 450 + rng.nextInt(220);
        long id;
        try (PreparedStatement p = c.prepareStatement("INSERT INTO characters (account_id, realm,"
                + " last_login_ws, last_ip, hair_colour, top_colour, trouser_colour, skin_colour, head_sprite, body_sprite, male,"
                + " block_chat, block_private, block_trade, block_duel, camera_auto, one_mouse, sound_off, iron_mode, cache_key,"
                + " cache_type, cache_value, quest_id, quest_stage, kill_npc, kill_count, eq_slot, eq_item, eq_amount, eq_noted,"
                + " inv_item, inv_amount, inv_noted, inv_worn, skill_cur, skill_max, skill_xp, quest_points, pk_kills, pk_deaths,"
                + " npc_kills, combat_style, fatigue, x, y, holder) SELECT a.id, ?, ?, '0.0.0.0', 2, 8, 14,"
                + " 0, 1, 2, true, 0, 0, 0, 0, false, false, false, ?, '{}', '{}', '{}', '{}', '{}', ?, ?, ?, ?, ?, ?, ?, ?, ?, ?,"
                + " ?, ?, ?, ?, 0, 0, ?, 0, ?, ?, ?, ? FROM accounts a WHERE a.username = ? RETURNING id")) {
            int n = 1;
            p.setInt(n++, realm);
            p.setLong(n++, seen / 1000);
            if (iron == null) {
                p.setNull(n++, java.sql.Types.INTEGER);
            } else {
                p.setInt(n++, iron);
            }
            p.setArray(n++, c.createArrayOf("integer", killNpc));
            p.setArray(n++, c.createArrayOf("integer", killCount));
            p.setArray(n++, c.createArrayOf("integer", eqSlot));
            p.setArray(n++, c.createArrayOf("integer", eq));
            p.setArray(n++, c.createArrayOf("integer", eqAmount));
            p.setArray(n++, c.createArrayOf("boolean", eqNoted));
            p.setArray(n++, c.createArrayOf("integer", inv));
            p.setArray(n++, c.createArrayOf("integer", invAmount));
            p.setArray(n++, c.createArrayOf("boolean", invFalse));
            p.setArray(n++, c.createArrayOf("boolean", invFalse));
            p.setArray(n++, c.createArrayOf("integer", cur));
            p.setArray(n++, c.createArrayOf("integer", max));
            p.setArray(n++, c.createArrayOf("bigint", xp));
            p.setInt(n++, rng.nextInt(level + 1));
            p.setInt(n++, npcKills);
            p.setInt(n++, rng.nextInt(150_000));
            p.setInt(n++, x);
            p.setInt(n++, y);
            p.setLong(n++, online ? 1 : 0);
            p.setString(n, account);
            try (ResultSet rs = p.executeQuery()) {
                rs.next();
                id = rs.getLong(1);
            }
        }
        try (PreparedStatement p = c.prepareStatement("INSERT INTO character_banks (character_id, item, amount, noted)"
                + " VALUES (?, ?, ?, ?)")) {
            Integer[] bank = {10, 373, 75, 401, 402, 183, 33, 34, 1370, 16};
            Integer[] amounts = {1 + rng.nextInt(9_000_000), 1 + rng.nextInt(2000), 1, 1, 1, 1, 1 + rng.nextInt(50_000),
                1 + rng.nextInt(50_000), 1, 2};
            Boolean[] noted = new Boolean[bank.length];
            java.util.Arrays.fill(noted, false);
            p.setLong(1, id);
            p.setArray(2, c.createArrayOf("integer", bank));
            p.setArray(3, c.createArrayOf("integer", amounts));
            p.setArray(4, c.createArrayOf("boolean", noted));
            p.executeUpdate();
        }
        if (online) {
            try (PreparedStatement p = c.prepareStatement("INSERT INTO game_sessions (account_id, realm, world, instance, claimed_at)"
                    + " SELECT account_id, realm, ?, 1, now() FROM characters WHERE id = ?"
                    + " ON CONFLICT (account_id, realm) DO UPDATE SET world = excluded.world, instance = 1, claimed_at = now()")) {
                p.setInt(1, world);
                p.setLong(2, id);
                p.executeUpdate();
            }
        }
        try (PreparedStatement p = c.prepareStatement("INSERT INTO game_session_log (login_ms, instance, seq, world, realm, account_id,"
                + " character_id, user_id, username, ip, port, websocket, client_family, client_version, android, reconnect, response,"
                + " login_combat, login_total, logout_ms, logout_reason, logout_combat, logout_total)"
                + " SELECT ?, 1, ?, ?, ?, a.id, ?, ?, a.username, ?, 43594, false, 'custom', 235, false, false, 0, ?, ?, ?,"
                + " CAST(? AS session_end), ?, ? FROM accounts a WHERE a.username = ?")) {
            p.setLong(1, seen - 600_000 - rng.nextInt(3_600_000));
            p.setInt(2, seq);
            p.setInt(3, world);
            p.setInt(4, realm);
            p.setLong(5, id);
            if (user == null) {
                p.setNull(6, java.sql.Types.BIGINT);
            } else {
                p.setLong(6, user);
            }
            p.setString(7, "203.0.113." + (1 + rng.nextInt(250)));
            p.setInt(8, combat);
            p.setInt(9, total);
            if (online) {
                p.setNull(10, java.sql.Types.BIGINT);
                p.setNull(11, java.sql.Types.VARCHAR);
                p.setNull(12, java.sql.Types.INTEGER);
                p.setNull(13, java.sql.Types.INTEGER);
            } else {
                p.setLong(10, seen);
                p.setString(11, "logout");
                p.setInt(12, combat);
                p.setInt(13, total);
            }
            p.setString(14, account);
            p.executeUpdate();
        }
        return seq + 1;
    }
}
