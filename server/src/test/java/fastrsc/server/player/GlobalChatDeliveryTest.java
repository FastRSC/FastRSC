package fastrsc.server.player;

import static org.junit.jupiter.api.Assertions.assertArrayEquals;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.Settings;
import fastrsc.server.TestWorld;
import fastrsc.server.login.SkillTable;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.GameLogRow;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Isaac;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.social.LocalBackbone;
import fastrsc.server.social.Notice;
import fastrsc.server.view.ViewUpdater;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.SplittableRandom;
import org.junit.jupiter.api.Test;

/**
 * The global-message phase ({@code World.processGlobalMessageQueue}, reference World.java:1081-1112) sends every player
 * the bytes a line made for that player alone gives: readers of every client version, colour and setting, senders
 * muted, mods, ignored, and from another world. Each run below is upstream's loop with a message encoded once a reader,
 * then the phase, over players made alike from one seed; the bytes, the game log rows and what throws must agree.
 * Needs {@code -Dfastrsc.dataRoot}.
 */
class GlobalChatDeliveryTest {

    private static final int[] VERSIONS = {10010, 38, 69, 115, 140, 177, 196, 198, 199, 201, 202, 203, 235};
    private static final String[] COLOURS = {"@red@", "@gre@", "@yel@", "@whi@", ""};
    private static final int PLAYERS = 400;
    private static final int TICKS = 30;
    private static final int READ_REQ = 40;

    /** What one run sent and logged, tick by tick. */
    private record Run(List<List<byte[]>> bytes, List<String> rows, List<String> thrown, int[] sent) {}

    @Test
    void every_reader_gets_the_bytes_of_its_own_line() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf", Map.of("want_global_friend", "true", "global_message_cooldown", "0",
                "global_message_reading_total_level_req", String.valueOf(READ_REQ)));
        for (long seed = 1; seed <= 3; seed++) {
            Run upstream = run(world, seed, true);
            Run phase = run(world, seed, false);
            assertEquals(upstream.rows, phase.rows, "seed " + seed + ": game log rows");
            assertEquals(upstream.thrown, phase.thrown, "seed " + seed + ": what threw");
            for (int t = 0; t < TICKS; t++) {
                for (int i = 0; i < PLAYERS; i++) {
                    assertArrayEquals(upstream.bytes.get(t).get(i), phase.bytes.get(t).get(i),
                            "seed " + seed + ", tick " + t + ", player " + i);
                }
            }
            // The run reached what it means to cover: lines sent as QUEST lines and as private messages, a pass thrown out of.
            assertTrue(upstream.sent[0] > 1_000, upstream.sent[0] + " QUEST lines");
            assertTrue(upstream.sent[1] > 20, upstream.sent[1] + " private lines");
            assertTrue(upstream.thrown.size() >= 1, "no pass threw");
        }
    }

    /**
     * A name online in both realms: its session here reads a line its session in the other realm sent, as anyone does;
     * a hopped sender, the name's session in this realm, does not read its line from the world it left; the sender's own
     * world shows it its line once. A deliberate deviation (design §2, D-pm-every-realm).
     */
    @Test
    void the_names_session_in_the_other_realm_reads_its_line() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf", Map.of("want_global_friend", "true", "global_message_cooldown", "0",
                "global_message_reading_total_level_req", "0"));
        SkillTable skills = SkillTable.of(world.config);
        Player ann = reader(world, skills, "ann", 0);
        Player bob = reader(world, skills, "bob", 1);
        List<Player> players = List.of(ann, bob);
        WorldEntry entry = new WorldEntry(world, new ViewUpdater(world));
        Settings settings = Settings.read(fastrsc.world.config.ConfSettings.empty(), world.config.game().gameTick(), true);
        PlayerTick tick = new PlayerTick(world, settings, entry, i -> null, p -> true, p -> {});
        tick.packets().friends().wire(new LocalBackbone(List.of(), h -> null), () -> players, false);
        GlobalChat chat = tick.packets().globalChat();

        chat.arrived(new Notice.GlobalMessage(Notice.Channel.GLOBAL, ann.usernameHash, "ann", 10, -1, "from the other realm", true));
        chat.process(players);
        assertEquals(1, heard(ann, "from the other realm"), "the name's session in the other realm is another player");
        assertEquals(1, heard(bob, "from the other realm"), "everyone else reads it");

        chat.arrived(new Notice.GlobalMessage(Notice.Channel.GLOBAL, ann.usernameHash, "ann", 10, -1, "from a world left", false));
        chat.process(players);
        assertEquals(0, heard(ann, "from a world left"), "the hopped sender read it on the world it left");
        assertEquals(1, heard(bob, "from a world left"));

        chat.add(ann, "From here");
        chat.process(players);
        assertEquals(1, heard(ann, "From here"), "the sender reads its own line once");
        assertEquals(1, heard(bob, "From here"));
    }

    /** A player of the custom client in Lumbridge, reading global chat as QUEST lines. */
    private static Player reader(GameWorld world, SkillTable skills, String name, int index) {
        Player p = new Player(name, fastrsc.server.login.Logins.usernameToHash(name), skills.count(), 0);
        p.index = index;
        p.databaseId = index + 1;
        p.loggedIn = true;
        System.arraycopy(skills.minLevels(), 0, p.level, 0, p.level.length);
        System.arraycopy(skills.minLevels(), 0, p.maxLevel, 0, p.maxLevel.length);
        p.x = 120;
        p.y = 650;
        p.groupId = 10;
        p.profile = ClientProfile.of(10010, ClientProfile.LoginLimits.NONE, false);
        p.cache.put("accepted_global_rules", true);
        return p;
    }

    /** How many times the line was sent to {@code p} since last asked. */
    private static int heard(Player p, String line) {
        String sent = new String(p.out.take(), java.nio.charset.StandardCharsets.ISO_8859_1);
        int n = 0;
        for (int at = sent.indexOf(line); at >= 0; at = sent.indexOf(line, at + 1)) {
            n++;
        }
        return n;
    }

    private static Run run(GameWorld world, long seed, boolean upstream) {
        SplittableRandom r = new SplittableRandom(seed);
        SkillTable skills = SkillTable.of(world.config);
        List<Player> players = new ArrayList<>();
        for (int i = 0; i < PLAYERS; i++) {
            players.add(player(world, skills, r, i));
        }
        // A few readers ignore a few others.
        for (Player p : players) {
            if (r.nextInt(4) == 0) {
                for (int k = r.nextInt(1, 30); k > 0; k--) {
                    p.ignores.add(players.get(r.nextInt(PLAYERS)).usernameHash);
                }
            }
        }
        WorldEntry entry = new WorldEntry(world, new ViewUpdater(world));
        Settings settings = Settings.read(fastrsc.world.config.ConfSettings.empty(), world.config.game().gameTick(), true);
        PlayerTick tick = new PlayerTick(world, settings, entry, i -> null, p -> true, p -> {});
        Friends friends = tick.packets().friends();
        friends.wire(new LocalBackbone(List.of(), h -> null), () -> players, false);
        GlobalChat chat = tick.packets().globalChat();
        List<String> rows = new ArrayList<>();
        world.gameLogs.tap = row -> rows.add(row(row));
        List<List<byte[]>> bytes = new ArrayList<>();
        List<String> thrown = new ArrayList<>();
        int[] sent = new int[2];
        Player bad = null;
        try {
            for (int t = 0; t < TICKS; t++) {
                for (int k = r.nextInt(8); k > 0; k--) {
                    Player s = players.get(r.nextInt(PLAYERS));
                    if (chat.eligible(s)) {
                        chat.add(s, "line " + t + " ~ab~ " + "é".repeat(r.nextInt(2)) + "x".repeat(r.nextInt(170)));
                    }
                }
                if (r.nextInt(3) == 0) {
                    // Another world's line; some from a player since hopped here, some from the name's session in the
                    // other realm.
                    Player from = r.nextBoolean() ? players.get(r.nextInt(PLAYERS)) : null;
                    chat.arrived(new Notice.GlobalMessage(Notice.Channel.GLOBAL, from != null ? from.usernameHash : 1_000_000 + t,
                            from != null ? from.username : "far" + t, r.nextInt(11), 0, "from afar " + t, r.nextBoolean()));
                }
                if (t == TICKS / 2) {
                    // A colour of another type throws out of the pass where that reader comes.
                    bad = players.get(r.nextInt(PLAYERS / 2, PLAYERS));
                    bad.cache.put("global_message_color", 7L);
                    // A reader shown the line below as a QUEST line.
                    bad.cache.remove("private_message_global");
                    bad.cache.remove("setting_block_global_friend");
                    bad.cache.remove("setting_block_all_private");
                    bad.privacy[1] = 0;
                    bad.x = 120;
                    bad.y = 650;
                    bad.maxLevel[0] = READ_REQ;
                    bad.ignores.removeIf(h -> h == players.getFirst().usernameHash);
                    chat.add(players.getFirst(), "a line every reader is shown");
                }
                if (t == TICKS / 2 + 2) {
                    bad.cache.put("global_message_color", "@red@");
                }
                try {
                    if (upstream) {
                        upstreamPhase(world, entry, friends, chat, players, sent);
                    } else {
                        chat.process(players);
                    }
                } catch (IllegalArgumentException e) {
                    thrown.add(t + ": " + e.getMessage());
                }
                List<byte[]> now = new ArrayList<>();
                for (Player p : players) {
                    now.add(p.out.take());
                }
                bytes.add(now);
            }
        } finally {
            world.gameLogs.tap = null;
        }
        return new Run(bytes, rows, thrown, sent);
    }

    /**
     * The phase as upstream's loop runs it: each message, then each player, the message encoded for it alone. Its line is
     * {@link GlobalChat.Quest#line}'s, upstream's for each reader (GlobalChatLineTest).
     */
    static void upstreamPhase(GameWorld world, WorldEntry entry, Friends friends, GlobalChat chat, List<Player> players,
            int[] sent) {
        for (GlobalChat.GlobalMessage gm; (gm = chat.queued().poll()) != null; ) {
            GlobalChat.Quest quest = new GlobalChat.Quest(gm);
            for (Player p : players) {
                boolean asPrivate = GlobalChat.reader(p).asPrivate;
                if (gm.elsewhere() && !gm.otherRealm() && p.usernameHash == gm.sender().usernameHash) {
                    continue;
                }
                if (p == gm.sender()) {
                    world.gameLog(GameLogRow.Table.PRIVATE_MESSAGE_LOGS, p, null, p.username, gm.message(), "Global$");
                    if (asPrivate) {
                        p.send(new Outbound.PrivateMessageSent("Global$", gm.message()));
                    } else {
                        p.send(new Outbound.ServerMessage(0, 3, quest.line(p)));
                    }
                } else if (!entry.blockGlobalFriend(p)) {
                    boolean reads = p.privacySetting(1) == 0 || p.privacySetting(1) == 1;
                    if (reads && !p.ignores.contains(gm.sender().usernameHash) || gm.sender().isMod()) {
                        if (asPrivate) {
                            friends.globalAsPrivate(p, gm.sender(), gm.message());
                            sent[1]++;
                        } else {
                            p.send(new Outbound.ServerMessage(0, 3, quest.line(p)));
                            sent[0]++;
                        }
                    }
                }
            }
        }
    }

    private static Player player(GameWorld world, SkillTable skills, SplittableRandom r, int i) {
        String name = "reader" + i;
        Player p = new Player(name, fastrsc.server.login.Logins.usernameToHash(name), skills.count(), 0);
        p.index = i;
        p.databaseId = i + 1;
        p.loggedIn = true;
        System.arraycopy(skills.minLevels(), 0, p.level, 0, p.level.length);
        System.arraycopy(skills.minLevels(), 0, p.maxLevel, 0, p.maxLevel.length);
        // Most are past the reading requirement; some short of it.
        if (r.nextInt(10) != 0) {
            p.maxLevel[0] = READ_REQ;
        }
        // Some on Tutorial Island, the rest in Lumbridge.
        p.x = r.nextInt(30) == 0 ? 200 : 120;
        p.y = p.x == 200 ? 750 : 650;
        p.groupId = switch (r.nextInt(40)) {
            case 0 -> 0;
            case 1 -> 2;
            case 2 -> 8;
            case 3 -> 5;
            default -> 10;
        };
        int version = VERSIONS[r.nextInt(VERSIONS.length)];
        ClientProfile.Family family = ClientProfile.Family.of(version);
        p.profile = ClientProfile.of(version, ClientProfile.LoginLimits.NONE, false);
        switch (Codecs.framing(family)) {
            case CUSTOM -> {}
            case ISAAC -> p.out.authentic(new Isaac(new int[] {i, 7, 11, 13}), family);
            default -> p.out.plain(Codecs.framing(family), Codecs.generator(family, world));
        }
        if (r.nextInt(6) == 0) {
            p.cache.put("global_message_color", COLOURS[r.nextInt(COLOURS.length)]);
        }
        if (r.nextInt(15) == 0) {
            p.cache.put("private_message_global", true);
        }
        p.privacy[1] = r.nextInt(3);
        if (r.nextInt(5) == 0) {
            p.cache.put("setting_block_all_private", r.nextBoolean());
        }
        // Global chat off.
        if (r.nextInt(12) == 0) {
            p.cache.put("setting_block_global_friend", true);
        }
        p.cache.put("accepted_global_rules", true);
        switch (r.nextInt(20)) {
            case 0 -> p.flags = p.flags.with(fastrsc.server.persist.CharacterStore.Flag.MUTE_EXPIRES, -1L);
            case 1 -> p.flags = p.flags.with(fastrsc.server.persist.CharacterStore.Flag.MUTE_EXPIRES, world.wallTime() + 3_600_000L);
            case 2 -> p.flags = p.flags.with(fastrsc.server.persist.CharacterStore.Flag.MUTE_EXPIRES, -1L).with(fastrsc.server.persist.CharacterStore.Flag.SHADOW_MUTE, true);
            case 3 -> p.flags = p.flags.with(fastrsc.server.persist.CharacterStore.Flag.GLOBAL_MUTE, -1L);
            case 4 -> p.flags = p.flags.with(fastrsc.server.persist.CharacterStore.Flag.GLOBAL_MUTE, world.wallTime() + 3_600_000L);
            default -> {}
        }
        return p;
    }

    private static String row(GameLogRow row) {
        return row.table() + " " + row.actor() + " " + row.target() + " " + row.values();
    }
}
