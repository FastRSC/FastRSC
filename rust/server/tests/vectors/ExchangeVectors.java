import fastrsc.server.Settings;
import fastrsc.server.login.Logins;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Shop;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Party;
import fastrsc.server.model.player.Player;
import fastrsc.server.player.PlayerTick;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.protocol.Isaac;
import fastrsc.server.rng.Streams;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.PrintStream;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HexFormat;
import java.util.Map;
import java.util.TreeMap;

/**
 * Runs a script of trade, duel, bank, shop and party packets against the Java server's own classes, with players
 * built directly in a world of the data root, and writes what happened, which tests/exchange.rs holds the Rust port
 * to line by line: what each packet's handler threw, the bytes each player's outbox took as its client's generator
 * wrote them, each player's line where it changed, and the streams drawn.
 *
 * <p>{@code java -cp server/build/libs/fastrsc-server.jar rust/server/tests/vectors/ExchangeVectors.java <data root>
 * rust/server/tests/vectors/exchange-trade.script > rust/server/tests/vectors/exchange-trade.txt}
 */
public final class ExchangeVectors {
    static final long SEED = 20260112L;
    static final long CLOCK_ORIGIN = 1_750_000_000_000L;
    static final int PLAYERS = 8;
    static final HexFormat HEX = HexFormat.of();
    static PrintStream out;
    static GameWorld world;
    static PlayerTick tick;
    static WorldEntry entry;
    static Player[] players;
    static Player[] slots;
    static String[] written;
    /** Set by a script's first {@code wear}: each player's line then ends with the sprite slots and the presets. */
    static boolean wearing;

    static int n(String s) {
        return Integer.parseInt(s);
    }

    static String text(String s) {
        return s.equals("~") ? null : s.replace('+', ' ');
    }

    static Object call(Object target, String name, Object... args) {
        try {
            for (Method m : target.getClass().getDeclaredMethods()) {
                if (m.getName().equals(name) && m.getParameterCount() == args.length) {
                    m.setAccessible(true);
                    return m.invoke(target, args);
                }
            }
        } catch (java.lang.reflect.InvocationTargetException e) {
            if (e.getCause() instanceof RuntimeException r) {
                throw r;
            }
            throw new IllegalStateException(e.getCause());
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
        throw new IllegalStateException(name);
    }

    static String thrown(RuntimeException e) {
        if (System.getenv("EXCHANGE_TRACE") != null) {
            e.printStackTrace();
        }
        return "threw " + e.getClass().getName();
    }

    static void build(Path dataRoot, String[] a) throws Exception {
        Map<String, String> overrides = new TreeMap<>();
        for (int i = 2; i < a.length; i++) {
            overrides.put(a[i].substring(0, a[i].indexOf('=')), a[i].substring(a[i].indexOf('=') + 1));
        }
        ConfSettings raw = ConfSettings.empty().read(dataRoot.resolve("connections.conf")).read(dataRoot.resolve(a[1])).override(overrides);
        ServerConfig config = ConfigParser.parse(raw, dataRoot, a[1]);
        world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(SEED), CLOCK_ORIGIN, config.game().gameTick());
        entry = new WorldEntry(world, new ViewUpdater(world));
        // Content's check of what is worn against the max levels: the players here wear nothing it takes off.
        world.checkEquipment = p -> {};
        players = new Player[PLAYERS];
        slots = new Player[PLAYERS];
        written = new String[PLAYERS];
        tick = new PlayerTick(world, Settings.read(raw, config.game().gameTick(), true), entry, i -> slots[i],
                p -> !p.removed && slots[p.index] == p, p -> out.println("save " + p.username));
        tick.packets().parties = new fastrsc.server.player.Parties(world, () -> {
            java.util.List<Player> list = new java.util.ArrayList<>();
            for (Player p : slots) {
                if (p != null) {
                    list.add(p);
                }
            }
            return list;
        }, i -> slots[i]);
        world.saveTogether = (p, q) -> out.println("saveTogether " + p.username + " " + q.username);
        world.link = (p, q) -> out.println("link " + p.username + " " + q.username);
        world.queueSave = p -> out.println("queueSave " + p.username);
        world.onlinePlayer = hash -> {
            for (Player p : slots) {
                if (p != null && p.usernameHash == hash) {
                    return p;
                }
            }
            return null;
        };
    }

    static String items(Iterable<Item> items) {
        StringBuilder b = new StringBuilder();
        for (Item i : items) {
            b.append(i.id).append('*').append(i.amount).append(i.noted ? "n" : "").append(i.wielded ? "w" : "").append('.');
        }
        return b.toString();
    }

    static String name(Player p) {
        return p == null ? "-" : p.username;
    }

    static String line(Player p) {
        StringBuilder b = new StringBuilder();
        b.append(p.x).append(',').append(p.y).append(" busy=").append(p.busy).append(" inv=").append(items(p.inventory)).append(" bank=")
                .append(items(p.bank)).append(" eq=");
        for (int i = 0; i < p.equipment.length; i++) {
            Item e = p.equipment[i];
            if (e != null) {
                b.append(i).append(':').append(e.id).append('*').append(e.amount).append('.');
            }
        }
        b.append(" trade=").append(p.trade.active).append('/').append(name(p.trade.recipient)).append('/').append(p.trade.accepted)
                .append('/').append(p.trade.confirmAccepted).append('/').append(items(p.trade.offer));
        b.append(" duel=").append(p.duel.active).append('/').append(name(p.duel.recipient)).append('/').append(p.duel.accepted)
                .append('/').append(p.duel.confirmAccepted).append('/').append(items(p.duel.offer)).append('/');
        for (boolean o : p.duel.options) {
            b.append(o ? '1' : '0');
        }
        b.append(" shop=").append(p.shop == null ? -1 : world.shops.indexOf(p.shop)).append(" banking=").append(p.accessingBank);
        b.append(" party=");
        if (p.party != null) {
            b.append(p.party.name).append('/').append(p.party.tag).append('/').append(p.party.leader == null ? "-" : p.party.leader.username)
                    .append('/').append(p.party.settings[0]).append(p.party.settings[1]).append(p.party.settings[2]).append('/');
            for (Party.Member m : p.party.members) {
                b.append(m.username).append(':').append(m.rank).append(':').append(name(m.player)).append('.');
            }
        }
        b.append(" invite=").append(p.partyInvite != null).append(" hand=");
        if (p.handovers != null) {
            for (var h : p.handovers) {
                b.append(h.pair() & 0xfffff).append(':').append(h.giver()).append(':').append(h.item()).append(':').append(h.noted()).append(':')
                        .append(h.amount()).append(':').append(h.cause()).append('.');
            }
        }
        b.append(" pray=");
        for (boolean on : p.prayers) {
            b.append(on ? '1' : '0');
        }
        b.append(" cs=").append(p.combatState).append(" opp=").append(p.opponent instanceof Player q ? q.username : p.opponent == null ? "-" : "npc")
                .append(" walk=").append(p.walkToAction != null).append(" app=").append(p.appearanceChanged).append(" exp=")
                .append(p.expShared).append(" unreg=").append(p.unregistering).append('/').append(p.unregisterRequested);
        b.append(" cache=");
        for (Map.Entry<String, Object> e : p.cache.entrySet()) {
            b.append(e.getKey()).append(':').append(e.getValue()).append(';');
        }
        if (wearing) {
            b.append(" worn=");
            for (int sprite : p.wornItems) {
                b.append(sprite).append('.');
            }
            for (int k = 0; k < Player.BANK_PRESETS; k++) {
                b.append(" preset").append(k).append('=');
                for (Item i : p.presetInventory[k]) {
                    b.append(i == null ? "-" : i.id + "*" + i.amount + (i.noted ? "n" : "")).append('.');
                }
                b.append('/');
                for (Item i : p.presetEquipment[k]) {
                    b.append(i == null ? "-" : i.id + "*" + i.amount).append('.');
                }
            }
        }
        return b.toString().replace(' ', '_');
    }

    static void dump() {
        for (int k = 0; k < PLAYERS; k++) {
            Player p = players[k];
            if (p == null) {
                continue;
            }
            byte[] took = p.out.take();
            if (took.length > 0) {
                out.println("out " + k + " " + HEX.formatHex(took));
            }
            String line = line(p);
            if (!line.equals(written[k])) {
                written[k] = line;
                out.println("p" + k + " " + line);
            }
        }
        for (int i = 0; i < world.shops.size(); i++) {
            Shop s = world.shops.get(i);
            StringBuilder b = new StringBuilder("shop " + i);
            for (int j = 0; j < s.getShopSize(); j++) {
                b.append(' ').append(s.getShopItem(j).id).append('*').append(s.getShopItem(j).amount);
            }
            out.println(b);
        }
        for (Streams.Row r : world.streams.drawn(true)) {
            out.println("rng " + r.purpose() + " " + r.owner() + " " + r.counter());
        }
        StringBuilder b = new StringBuilder("events");
        for (var e : world.events.tracked()) {
            b.append(' ').append(e.name().replace(' ', '_')).append(':').append(e.ticksBeforeRun()).append(e.running() ? "" : "!");
        }
        out.println(b);
    }

    interface Act {
        void run();
    }

    static void act(String what, Act a) {
        String result = "ok";
        try {
            a.run();
        } catch (RuntimeException e) {
            result = thrown(e);
        }
        out.println(what + " " + result);
        dump();
    }

    static Inbound packet(String[] a) {
        Inbound.Op op = Inbound.Op.valueOf(a[2]);
        switch (a[0]) {
            case "trade", "duel" -> {
                boolean trade = a[0].equals("trade");
                int from = trade ? 5 : 8;
                boolean offer = op == Inbound.Op.PLAYER_ADDED_ITEMS_TO_TRADE_OFFER || op == Inbound.Op.DUEL_OFFER_ITEM;
                int count = a.length - from;
                int[] ids = offer ? new int[count] : null;
                int[] amounts = offer ? new int[count] : null;
                boolean[] noted = offer ? new boolean[count] : null;
                for (int i = 0; offer && i < count; i++) {
                    String[] item = a[from + i].split(",");
                    ids[i] = n(item[0]);
                    amounts[i] = n(item[1]);
                    noted[i] = item[2].equals("n");
                }
                return trade ? new Inbound.PlayerTrade(op, n(a[3]), offer ? count : 0, ids, amounts, noted, n(a[4]))
                        : new Inbound.PlayerDuel(op, n(a[3]), offer ? count : 0, ids, amounts, noted, n(a[4]), n(a[5]), n(a[6]), n(a[7]));
            }
            case "bank" -> {
                return new Inbound.Bank(op, n(a[3]), n(a[4]), a[5].equals("n"), n(a[6]), n(a[7]));
            }
            case "shop" -> {
                return new Inbound.Shop(op, n(a[3]), n(a[4]), n(a[5]), n(a[6]));
            }
            case "opt" -> {
                return new Inbound.Options(op, n(a[3]), n(a[4]), n(a[5]), n(a[6]), n(a[7]), n(a[8]), text(a[9]), n(a[10]), n(a[11]),
                        n(a[12]), text(a[13]), text(a[14]), text(a[15]));
            }
            default -> throw new IllegalArgumentException(a[0]);
        }
    }

    static void exec(Path dataRoot, String line) throws Exception {
        String[] a = line.split(" ");
        switch (a[0]) {
            case "world" -> build(dataRoot, a);
            case "player" -> {
                int k = n(a[1]);
                String name = text(a[2]);
                Player q = new Player(name, Logins.usernameToHash(name), entry.skills().count(), world.image.definitions().prayers().size());
                q.index = k;
                q.databaseId = 100 + k;
                q.x = n(a[4]);
                q.y = n(a[5]);
                q.membership.admitted();
                q.loggedIn = true;
                java.util.Arrays.fill(q.level, 50);
                java.util.Arrays.fill(q.maxLevel, 50);
                java.util.Arrays.fill(q.xp, 101333);
                var restore = fastrsc.server.player.PlayerStatRestore.class.getDeclaredConstructor(GameWorld.class, Player.class,
                        fastrsc.server.login.SkillTable.class);
                restore.setAccessible(true);
                q.statRestore = restore.newInstance(world, q, fastrsc.server.login.SkillTable.of(world.config));
                q.profile = ClientProfile.of(n(a[3]), new ClientProfile.LoginLimits(n(a[6]), 10000, 10000, 10000, 10000, 100, false), false);
                ClientProfile.Family f = q.profile.family();
                switch (Codecs.framing(f)) {
                    case CUSTOM -> {}
                    case ISAAC -> q.out.authentic(new Isaac(new int[] {k + 1, 2, 3, 4}), f);
                    case CLEAR, U16 -> q.out.plain(Codecs.framing(f), Codecs.generator(f, world));
                }
                world.regions.moved(q);
                players[k] = q;
                slots[k] = q;
            }
            case "offline" -> slots[n(a[1])] = null;
            case "place" -> {
                Player q = players[n(a[1])];
                q.x = n(a[2]);
                q.y = n(a[3]);
                world.regions.moved(q);
            }
            case "stat" -> {
                Player q = players[n(a[1])];
                q.level[n(a[2])] = n(a[3]);
                q.maxLevel[n(a[2])] = n(a[4]);
            }
            case "inv" -> players[n(a[1])].inventory.add(new Item(n(a[2]), n(a[3]), a[4].equals("n"), a[5].equals("w")));
            case "banked" -> players[n(a[1])].bank.add(new Item(n(a[2]), n(a[3]), false, false));
            case "invdel" -> {
                var inventory = players[n(a[1])].inventory;
                if (inventory.size() > 0) {
                    inventory.remove(n(a[2]) % inventory.size());
                }
            }
            case "eq" -> players[n(a[1])].equipment[n(a[2])] = new Item(n(a[3]), n(a[4]), false, true);
            case "wear" -> {
                // On: in the equipment tab's slot where the world has the tab and the slot is free, else wielded in
                // the inventory; an item nobody wears is carried.
                wearing = true;
                Player q = players[n(a[1])];
                var def = world.image.definitions().item(n(a[2]));
                boolean wearable = def != null && def.isWearable();
                if (wearable && world.config.custom().wantEquipmentTab()) {
                    if (q.equipment[def.wornItemIndex()] == null) {
                        q.equipment[def.wornItemIndex()] = new Item(n(a[2]), n(a[3]), false, true);
                    }
                } else if (q.inventory.size() < 30) {
                    q.inventory.add(new Item(n(a[2]), n(a[3]), false, wearable));
                }
            }
            case "pass" -> world.savePass++;
            case "ground" -> {
                // The OpenPK points of a player, and what lies at its feet with each item's owner.
                Player q = players[n(a[1])];
                StringBuilder sb = new StringBuilder("ground " + q.openPkPoints + " ");
                for (fastrsc.server.model.GroundItem g : world.ground.at(q.x, q.y)) {
                    sb.append(g.id).append('*').append(g.amount).append(g.noted ? "n" : "").append('/').append(g.owner).append('.');
                }
                out.println(sb);
            }
            case "committed" -> players[n(a[1])].committedPass = world.savePass - 1;
            case "set" -> {
                Player q = players[n(a[1])];
                switch (a[2]) {
                    case "iron" -> q.ironMan = n(a[3]);
                    case "points" -> q.openPkPoints = Long.parseLong(a[3]);
                    case "privacy" -> q.privacy[n(a[3])] = n(a[4]);
                    case "ignore" -> q.ignores.add(players[n(a[3])].usernameHash);
                    case "friend" -> q.friends.put(players[n(a[3])].usernameHash, players[n(a[3])].username);
                    case "busy" -> q.busy = a[3].equals("1");
                    case "pray" -> q.prayers[n(a[3])] = a[4].equals("1");
                    case "group" -> q.groupId = n(a[3]);
                    case "banking" -> q.accessingBank = a[3].equals("1");
                    case "cachei" -> q.cache.put(a[3], n(a[4]));
                    case "cacheb" -> q.cache.put(a[3], a[4].equals("1"));
                    case "male" -> q.male = a[3].equals("1");
                    case "fatigue" -> q.fatigue = n(a[3]);
                    default -> throw new IllegalArgumentException(a[2]);
                }
            }
            case "newshop" -> {
                Shop.Stock[] stock = new Shop.Stock[a.length - 6];
                for (int i = 6; i < a.length; i++) {
                    String[] item = a[i].split(",");
                    stock[i - 6] = new Shop.Stock(n(item[0]), n(item[1]));
                }
                world.registerShop(new Shop(a[1].equals("1"), n(a[2]), n(a[3]), n(a[4]), n(a[5]), stock));
            }
            case "openshop" -> tick.packets().shops().setAccessingShop(players[n(a[1])], world.shops.get(n(a[2])));
            case "showshop" -> {
                Player q = players[n(a[1])];
                act(line, () -> tick.packets().shops().show(q, world.shops.get(n(a[2]))));
            }
            case "showbank" -> {
                Player q = players[n(a[1])];
                act(line, () -> tick.packets().items().showBank(q));
            }
            case "trade", "duel", "bank", "shop", "opt" -> {
                Player q = players[n(a[1])];
                Inbound in = packet(a);
                act(line, () -> tick.packets().handle(q, in));
            }
            case "unregister" -> {
                Player q = players[n(a[1])];
                act(line, () -> {
                    // The request's own half (PlayerTick.processLogout) reaches the sleep words, which this world has none of.
                    q.unregistering = true;
                    out.println("left " + tick.processLogout(q));
                });
            }
            case "tick" -> {
                for (int i = 0; i < (a.length > 1 ? n(a[1]) : 1); i++) {
                    out.println("tick " + world.tick());
                    for (Player q : players) {
                        if (q == null || q.removed) {
                            continue;
                        }
                        try {
                            call(tick, "processTick", q);
                        } catch (RuntimeException e) {
                            out.println(q.username + " " + thrown(e));
                        }
                    }
                    world.events.runNonPlayer();
                    world.events.cleanup();
                    dump();
                    for (Player q : players) {
                        if (q != null) {
                            q.hasMoved = false;
                            q.spriteChanged = false;
                            q.teleporting = false;
                            q.appearanceChanged = false;
                        }
                    }
                    world.advanceTick();
                }
            }
            default -> throw new IllegalArgumentException(line);
        }
    }

    public static void main(String[] args) throws Exception {
        out = new PrintStream(new java.io.FileOutputStream(java.io.FileDescriptor.out), false, StandardCharsets.UTF_8);
        PrintStream err = System.err;
        // GameWorld.log writes to the standard error: each of its lines without the world's "[name] tick n: ".
        System.setErr(new PrintStream(new java.io.OutputStream() {
            final java.io.ByteArrayOutputStream line = new java.io.ByteArrayOutputStream();

            @Override
            public void write(int b) {
                if (b != '\n') {
                    line.write(b);
                    return;
                }
                String text = line.toString(StandardCharsets.UTF_8);
                line.reset();
                int at = text.indexOf("] tick ");
                if (at < 0 || !text.startsWith("[")) {
                    err.println(text);
                } else {
                    String rest = text.substring(at);
                    out.println("log " + rest.substring(rest.indexOf(": ") + 2));
                }
            }
        }, true, StandardCharsets.UTF_8));
        Path dataRoot = Path.of(args[0]);
        for (String line : Files.readAllLines(Path.of(args[1]))) {
            if (line.isEmpty() || line.startsWith("#")) {
                continue;
            }
            try {
                exec(dataRoot, line);
            } catch (Exception e) {
                out.flush();
                throw new IllegalStateException(line, e);
            }
        }
        out.flush();
    }
}
