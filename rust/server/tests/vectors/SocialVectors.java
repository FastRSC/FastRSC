import fastrsc.world.config.ConfSettings;
import fastrsc.server.login.Logins;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.player.Chat;
import fastrsc.server.player.Friends;
import fastrsc.server.player.GlobalChat;
import fastrsc.server.player.WordFilter;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.rng.Streams;
import fastrsc.server.social.Backbone;
import fastrsc.server.social.LocalBackbone;
import fastrsc.server.view.ViewUpdater;
import fastrsc.server.protocol.Isaac;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.PrintStream;
import java.lang.reflect.Constructor;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import java.util.Random;

/**
 * Writes the socials' vectors from the Java server's own classes: a world not populated, players built field by field
 * and put in its world list, then public chat, the word filter, private messages, the friend and ignore packets, global
 * chat and what a login, a logout and a privacy change tell others, each line an operation and, after {@code " = "},
 * what was thrown or {@code ok}, then every player's outbox as bytes; tests/social.rs runs each operation on the Rust
 * port and compares the answer. {@code state} is the acting player's lists, queue and chat line.
 *
 * <p>{@code java -cp server/build/libs/fastrsc-server.jar rust/server/tests/vectors/SocialVectors.java <data root> >
 * rust/server/tests/vectors/social.txt}
 */
public final class SocialVectors {
    static PrintStream out;
    static final long SEED = 20260112L;
    static final long CLOCK_ORIGIN = 1_750_000_000_000L;
    static final HexFormat HEX = HexFormat.of();
    static Random r;

    static GameWorld world;
    static WorldEntry entry;
    static Friends friends;
    static Chat chat;
    static GlobalChat globalChat;
    static Method chatHandle;
    static Method friendsHandle;
    static Method privateMessage;
    static final List<Player> players = new ArrayList<>();
    static final Player[] slots = new Player[64];

    static String hex(String s) {
        return s.isEmpty() ? "-" : HEX.formatHex(s.getBytes(StandardCharsets.UTF_8));
    }

    static void op(String s) {
        out.println(s);
    }

    static List<Player> byIndex() {
        List<Player> list = new ArrayList<>();
        for (Player p : slots) {
            if (p != null) {
                list.add(p);
            }
        }
        return list;
    }

    static void words(Path dir, String name, String[] list) throws Exception {
        Files.write(dir.resolve(name + ".txt"), List.of(list), StandardCharsets.UTF_8);
        StringBuilder b = new StringBuilder("words " + name);
        for (String w : list) {
            b.append(' ').append(hex(w));
        }
        op(b.toString());
    }

    static void world(Path dataRoot, String conf, String[] bad, String[] good, String[] alert, Boolean spaces) throws Exception {
        ServerConfig config = ConfigParser.parse(ConfSettings.empty().read(dataRoot.resolve("connections.conf"))
                .read(dataRoot.resolve(conf)), dataRoot, conf);
        world = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(SEED), CLOCK_ORIGIN, config.game().gameTick());
        entry = new WorldEntry(world, new ViewUpdater(world));
        friends = new Friends(world, entry);
        entry.friends = friends;
        players.clear();
        java.util.Arrays.fill(slots, null);
        world.onlinePlayer = hash -> {
            for (Player p : byIndex()) {
                if (p.usernameHash == hash) {
                    return p;
                }
            }
            return null;
        };
        op("world " + conf);
        Path dir = Files.createTempDirectory("social-vectors");
        words(dir, "badwords", bad);
        words(dir, "goodwords", good);
        words(dir, "alertwords", alert);
        world.wordFilter = new WordFilter(dir, config, line -> {}, e -> {});
        world.wordFilter.load();
        if (spaces != null) {
            world.wordFilter.spaceFiltering = () -> spaces;
        }
        op("loaded " + (spaces == null ? "~" : spaces.toString()));
        Constructor<Chat> c = Chat.class.getDeclaredConstructor(GameWorld.class);
        c.setAccessible(true);
        chat = c.newInstance(world);
        Constructor<GlobalChat> g = GlobalChat.class.getDeclaredConstructor(GameWorld.class, WorldEntry.class, Chat.class, Friends.class);
        g.setAccessible(true);
        globalChat = g.newInstance(world, entry, chat, friends);
        var field = Friends.class.getDeclaredField("globalChat");
        field.setAccessible(true);
        field.set(friends, globalChat);
        chatHandle = Chat.class.getDeclaredMethod("handle", Player.class, String.class);
        chatHandle.setAccessible(true);
        friendsHandle = Friends.class.getDeclaredMethod("handle", Player.class, Inbound.Op.class, String.class);
        friendsHandle.setAccessible(true);
        privateMessage = GlobalChat.class.getDeclaredMethod("privateMessage", Player.class, String.class, String.class);
        privateMessage.setAccessible(true);
    }

    static void backbone(List<Backbone.Account> accounts) {
        LocalBackbone backbone = new LocalBackbone(accounts, hash -> {
            Player p = world.onlinePlayer.apply(hash);
            return p == null ? null : friends.peer(p);
        });
        backbone.receiver(friends);
        friends.wire(backbone, SocialVectors::byIndex, true);
        for (Backbone.Account a : accounts) {
            op("account " + hex(a.username()) + " " + hex(a.formerName()) + " " + a.groupId());
        }
        op("backbone");
    }

    static int k(Player p) {
        return players.indexOf(p);
    }

    static Player player(String name, int version, int group, int x, int y, int level) {
        int k = players.size();
        long hash = Logins.usernameToHash(name);
        Player p = new Player(name, hash, entry.skills().count(), world.image.definitions().prayers().size());
        players.add(p);
        p.profile = ClientProfile.of(version, ClientProfile.LoginLimits.NONE, false);
        p.clientVersion = version;
        ClientProfile.Family f = p.profile.family();
        int[] keys = {k + 1, 2, 3, 4};
        switch (Codecs.framing(f)) {
            case CUSTOM -> {}
            case ISAAC -> p.out.authentic(new Isaac(keys), f);
            case CLEAR, U16 -> p.out.plain(Codecs.framing(f), Codecs.generator(f, world));
        }
        p.groupId = group;
        p.x = x;
        p.y = y;
        for (int s = 0; s < p.maxLevel.length; s++) {
            p.maxLevel[s] = level;
            p.level[s] = level;
        }
        op("player " + k + " " + hex(name) + " " + hash + " " + version + " " + group + " " + x + " " + y + " " + level);
        return p;
    }

    static void friend(Player p, String name, String former) {
        long hash = Logins.usernameToHash(name);
        p.friends.put(hash, name);
        p.friendFormerNames.put(hash, former);
        op("friend " + k(p) + " " + hash + " " + hex(name) + " " + hex(former));
    }

    static void ignore(Player p, String name) {
        long hash = Logins.usernameToHash(name);
        p.ignores.add(hash);
        p.ignoreFormerHashes.put(hash, 0L);
        op("ignore " + k(p) + " " + hash);
    }

    static void privacy(Player p, int i, int value) {
        p.privacy[i] = value;
        op("privacy " + k(p) + " " + i + " " + value);
    }

    static void mute(Player p, Long expires, Long global, Boolean shadow) {
        p.flags = new CharacterStore.UserFlags(expires, global, shadow, false);
        op("mute " + k(p) + " " + (expires == null ? "~" : expires) + " " + (global == null ? "~" : global) + " "
                + (shadow == null ? "~" : shadow));
    }

    static void cache(Player p, String key, Object value) {
        p.cache.put(key, value);
        String kind = value instanceof Integer ? "i" : value instanceof Long ? "l" : value instanceof Boolean ? "b" : "s";
        op("cache " + k(p) + " " + key + " " + kind + " " + (value instanceof String s ? hex(s) : value.toString()));
    }

    static void tongues(Player p, boolean on) {
        p.speakTongues = on;
        op("tongues " + k(p) + " " + on);
    }

    static void icon(Player p, int icon) {
        p.preferredIcon = icon;
        op("icon " + k(p) + " " + icon);
    }

    static String takes() {
        StringBuilder b = new StringBuilder();
        for (Player p : players) {
            byte[] bytes = p.out.take();
            b.append(b.isEmpty() ? "" : "/").append(bytes.length == 0 ? "-" : HEX.formatHex(bytes));
        }
        return b.toString();
    }

    interface Call {
        void run() throws Exception;
    }

    static void tried(String line, Call c) {
        String result = "ok";
        try {
            c.run();
        } catch (InvocationTargetException e) {
            result = "!" + e.getCause().toString().replace(' ', '_');
        } catch (RuntimeException e) {
            result = "!" + e.toString().replace(' ', '_');
        } catch (Exception e) {
            throw new IllegalStateException(e);
        }
        op(line + " = " + result + " " + takes());
    }

    static void state(Player p) {
        StringBuilder b = new StringBuilder();
        p.friends.forEach((h, n) -> b.append(h).append(':').append(hex(n)).append(':').append(hex(p.friendFormerNames.getOrDefault(h, "?")))
                .append(','));
        b.append(" [");
        for (long h : p.ignores) {
            b.append(h).append(':').append(p.ignoreFormerHashes.get(h)).append(',');
        }
        b.append("] ").append(p.privateMessages.size()).append(' ');
        b.append(p.chat == null ? "~" : hex(p.chat.message()) + ":" + p.chat.muted()).append(' ');
        b.append(p.cache.get("say_delay")).append(' ').append(p.cache.get("setting_block_global_friend")).append(' ')
                .append(p.unregisterRequested).append(' ').append(friends.indexedCount());
        op("state " + k(p) + " = " + b);
    }

    static void admit(Player p, int index) {
        p.index = index;
        p.loggedIn = true;
        slots[index] = p;
        tried("admit " + k(p) + " " + index, () -> {
            friends.entered(p);
            friends.loggedIn(p);
        });
    }

    static void leave(Player p) {
        tried("leave " + k(p), () -> {
            friends.left(p);
            slots[p.index] = null;
            friends.loggedOut(p);
        });
    }

    static void say(Player p, String message) {
        p.chat = null;
        tried("say " + k(p) + " " + hex(message), () -> chatHandle.invoke(chat, p, Chat.clientLine(message)));
        state(p);
    }

    static void social(Player p, Inbound.Op o, String name) {
        tried("social " + k(p) + " " + o + " " + hex(name), () -> friendsHandle.invoke(friends, p, o, name));
        state(p);
    }

    static void pm(Player p, String to, String message) {
        tried("pm " + k(p) + " " + hex(to) + " " + hex(message), () -> privateMessage.invoke(globalChat, p, to, Chat.clientLine(message)));
        state(p);
    }

    static void queue(Player p) {
        tried("queue " + k(p), () -> friends.processMessageQueue(p));
    }

    static void global() {
        tried("global", () -> globalChat.process(byIndex()));
    }

    static void block(Player p, int value) {
        tried("block " + k(p) + " " + value, () -> entry.setPrivacySetting(p, 1, value));
    }

    static void renamed(String former, String now, boolean released) {
        tried("renamed " + hex(former) + " " + hex(now) + " " + released, () -> friends.renamed(former, now, released));
    }

    static void filter(Player p, String message) {
        String sent;
        try {
            sent = hex(world.wordFilter.filter(p, message, "public chat"));
        } catch (RuntimeException e) {
            sent = "!" + e.toString().replace(' ', '_');
        }
        op("filter " + k(p) + " " + hex(message) + " = " + sent);
    }

    static final String[] BAD = {"badword", "darn", "heck", "fudge", "ass", "sh1t", "a55hole", "nob"};
    static final String[] GOOD = {"class", "assassin", "heckler", "bass guitar", "snob"};
    static final String[] ALERT = {"password", "\"mod\"", "free gp", "\"x\""};
    /**
     * Good words read as patterns where one is found typed: none here is a word whose own text its pattern does not
     * match, which the filter's loop never leaves.
     */
    static final String[] META_GOOD = {"c++", "(lol", "a.b", "[x]", "class", "x{2}", "a|b"};
    static final String[] META_BAD = {"f*ck", "d.mn", "(bad", "badword", "b[a]d", "$$$"};
    static final String[] FRAGMENTS = {"badword", "BadWord", "b a d w o r d", "b.a.d.w.o.r.d", "8adw0rd", "darn", "D4rn", "d@rn", "heck",
        "h3ck", "heckler", "class", "Class", "assassin", "ASSASSIN", "a55", "ass", "bass guitar", "snob", "nob", "n0b", "fudge", "phudge",
        "fvdge", "@red@", "@gre@", "~123~", "@as5@", "~nob~", "@heck", "(lol", "c++", "a.b", "[x]", "w\\d", "q$1", "f*ck", "d.mn", "(bad",
        "b[a]d", "$$$", "password", "mod", "a mod b", "modern", "free gp", "x", " ", "  ", ".", "!", "?", "hello", "World", "i am", "13",
        "()", ")(", "ph", "vv", "\u00e9", "\u0130", "\u00df", "\ud83d\ude00", "1337", "5h1t", "sh1t", "a55hole", "A$$", ":", ";", "'",
        "@", "~", "@@@@@", "~~~~~", "@ab", "\\", "$1", "*", "+", "{2}", "|", "^", "_", "#", "-", "/"};

    static String message(int parts) {
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < parts; i++) {
            String f = FRAGMENTS[r.nextInt(FRAGMENTS.length)];
            b.append(f);
            if (r.nextInt(3) == 0) {
                b.append(' ');
            }
        }
        return b.toString();
    }

    static void filters(Path dataRoot, String conf, String[] bad, String[] good, String[] alert, Boolean spaces, int count) throws Exception {
        world(dataRoot, conf, bad, good, alert, spaces);
        backbone(List.of());
        Player p = player("Filter", 10111, 10, 120, 500, 50);
        filter(p, "");
        for (String f : FRAGMENTS) {
            filter(p, f);
            filter(p, f + f);
            filter(p, "a" + f + "b");
        }
        for (int i = 0; i < count; i++) {
            filter(p, message(1 + r.nextInt(6)));
        }
    }

    static void casing() {
        for (String f : FRAGMENTS) {
            op("strip " + hex(f) + " = " + hex(Chat.stripBadCharacters(f)));
        }
        op("upper " + hex("") + " = " + upper(""));
        for (int i = 0; i < 3000; i++) {
            String m = message(1 + r.nextInt(5));
            op("upper " + hex(m) + " = " + upper(m));
        }
    }

    static String upper(String m) {
        try {
            return hex(Chat.upperCaseAllFirst(Chat.stripBadCharacters(m)));
        } catch (RuntimeException e) {
            return "!" + e.getClass().getName();
        }
    }

    static final int[] VERSIONS = {10111, 235, 203, 177, 69, 38, 10009, 233, 202, 140};
    static final String[] NAMES = {"Alice", "Bob", "Carol", "Dave", "Eve", "Mallory", "Admin One", "Pmod", "Newbie", "Tutor", "Global",
        "Global$", "global$x", "Nobody", "", "Off Line", "Renamed", "staff two"};

    static void scenario(Path dataRoot, String conf, int steps) throws Exception {
        world(dataRoot, conf, BAD, GOOD, ALERT, null);
        List<Backbone.Account> accounts = new ArrayList<>();
        for (String n : new String[] {"Alice", "Bob", "Carol", "Dave", "Eve", "Mallory", "Newbie", "Tutor", "Off Line"}) {
            accounts.add(new Backbone.Account(n, n.equals("Carol") ? "Karol" : "", 10));
        }
        accounts.add(new Backbone.Account("Admin One", "", 1));
        accounts.add(new Backbone.Account("staff two", "", 3));
        accounts.add(new Backbone.Account("Pmod", "", 8));
        backbone(accounts);
        Player[] cast = new Player[10];
        String[] names = {"Alice", "Bob", "Carol", "Dave", "Eve", "Mallory", "Admin One", "Pmod", "Newbie", "Tutor"};
        int[] groups = {10, 10, 10, 10, 10, 10, 1, 8, 10, 10};
        for (int i = 0; i < cast.length; i++) {
            boolean tutor = names[i].equals("Tutor");
            cast[i] = player(names[i], VERSIONS[i], groups[i], tutor ? 200 : 120 + i, tutor ? 730 : 500, names[i].equals("Newbie") ? 1 : 40);
        }
        cast[2].formerName = "Karol";
        op("former 2 " + hex("Karol"));
        for (int i = 0; i < cast.length; i++) {
            for (int j = 0; j < cast.length; j++) {
                if (i != j && r.nextInt(3) == 0) {
                    friend(cast[i], names[j], j == 2 && r.nextBoolean() ? "Karol" : "");
                }
            }
            if (r.nextInt(3) == 0) {
                friend(cast[i], "Off Line", "");
            }
            if (r.nextInt(4) == 0) {
                ignore(cast[i], names[r.nextInt(6)]);
            }
            if (r.nextInt(3) == 0) {
                privacy(cast[i], 1, r.nextInt(3));
            }
            if (r.nextInt(5) == 0) {
                cache(cast[i], "private_message_global", true);
            }
            if (r.nextInt(5) == 0) {
                cache(cast[i], "setting_block_global_friend", r.nextBoolean());
            }
            if (r.nextInt(6) == 0) {
                cache(cast[i], "global_message_color", r.nextInt(4) == 0 ? (Object) 7 : "@yel@");
            }
        }
        mute(cast[4], CLOCK_ORIGIN + 3_600_000, null, null);
        mute(cast[5], -1L, null, true);
        mute(cast[3], null, CLOCK_ORIGIN + 7_200_000, null);
        icon(cast[6], 5);
        tongues(cast[1], true);
        for (int i = 0; i < cast.length; i++) {
            if (i != 3) {
                admit(cast[i], i + 1);
            }
        }
        Inbound.Op[] ops = {Inbound.Op.SOCIAL_ADD_FRIEND, Inbound.Op.SOCIAL_REMOVE_FRIEND, Inbound.Op.SOCIAL_ADD_IGNORE,
            Inbound.Op.SOCIAL_REMOVE_IGNORE, Inbound.Op.SOCIAL_ADD_DELAYED_IGNORE};
        for (int step = 0; step < steps; step++) {
            Player p = cast[r.nextInt(cast.length)];
            boolean in = slots[Math.max(p.index, 0)] == p;
            int what = r.nextInt(100);
            if (!in) {
                if (what < 30) {
                    admit(p, 1 + k(p));
                }
                continue;
            }
            if (what < 3) {
                leave(p);
            } else if (what < 25) {
                say(p, message(1 + r.nextInt(4)));
            } else if (what < 50) {
                social(p, ops[r.nextInt(ops.length)], NAMES[r.nextInt(NAMES.length)]);
            } else if (what < 75) {
                pm(p, NAMES[r.nextInt(NAMES.length)], message(1 + r.nextInt(4)));
            } else if (what < 88) {
                queue(p);
            } else if (what < 94) {
                global();
            } else if (what < 99) {
                block(p, r.nextInt(3));
            } else {
                mute(p, r.nextBoolean() ? null : CLOCK_ORIGIN + 60_000L * r.nextInt(100), null, r.nextBoolean() ? null : r.nextBoolean());
            }
            if (step % 7 == 0) {
                for (Player q : byIndex()) {
                    queue(q);
                }
                global();
            }
        }
        renamed("Bob", "Robert", false);
        renamed("Eve", "Eva", true);
        for (Player q : byIndex()) {
            state(q);
        }
    }

    public static void main(String[] args) throws Exception {
        out = new PrintStream(System.out, false, StandardCharsets.UTF_8);
        Path dataRoot = Path.of(args[0]);
        r = new Random(20261219L);
        casing();
        filters(dataRoot, "rsccabbage.conf", BAD, GOOD, ALERT, null, 4000);
        filters(dataRoot, "rsccabbage.conf", BAD, GOOD, ALERT, true, 4000);
        filters(dataRoot, "default.conf", META_BAD, META_GOOD, ALERT, true, 3000);
        filters(dataRoot, "default.conf", BAD, new String[0], new String[0], false, 1000);
        scenario(dataRoot, "rsccabbage.conf", 2500);
        scenario(dataRoot, "default.conf", 1500);
        scenario(dataRoot, "uranium.conf", 1000);
        out.flush();
        System.exit(0);
    }
}
