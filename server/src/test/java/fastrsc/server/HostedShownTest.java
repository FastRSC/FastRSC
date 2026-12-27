package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assertions.fail;

import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.player.Parties;
import fastrsc.server.player.Skulls;
import fastrsc.server.protocol.HostedCommandSamples.Sample;
import fastrsc.server.protocol.HostedCommandSamples.State;
import fastrsc.server.protocol.HostedCommandSamples.Two;
import fastrsc.server.protocol.HostedDecoder;
import fastrsc.server.protocol.HostedFacts;
import fastrsc.server.protocol.HostedGenerator;
import fastrsc.server.protocol.HostedView;
import fastrsc.server.protocol.Inbound;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.zip.GZIPInputStream;
import java.util.zip.GZIPOutputStream;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/**
 * What a hosted bot's engine answers of the others round its character, held to what the custom client is shown of
 * them (docs/hosted-engine.md §3, §6): one scenario played twice in lockstep, Sub on a socket and then on a seat, a
 * party mate and a stranger beside it on sockets. The socket run reads, tick by tick, what Sub's client knows of each
 * player and NPC its view holds: a player's name, combat level and skull as its last appearance gave them, its hits as
 * the last damage or hits update since the view took it in gave them, whether its party window names it; an NPC's hits
 * as its last damage update gave them; and Sub's own combat level. The seat run keeps each tick's bytes of the engine's
 * link. Both go to {@code hosted-shown-vectors.txt.gz}, which the engine's own test plays through its mirror and its
 * seat and holds each answer to (bot-lang-rs/engine's fleet.rs). The scenario: a party made, a stat a staff member
 * sets with no appearance sent, a skull, a party member's hits restored alone and beside a line, a fight with an NPC,
 * the stranger walking out of view. A deliberate deviation (design §2, D-hosted-engine).
 */
class HostedShownTest {

    private static final String SUB = "Sub";
    private static final String MATE = "Mate";
    private static final String FOE = "Foe";
    private static final long SEED = 11;
    private static final int MAN = 11;
    private static final int ATTACK = 0;
    private static final String VECTORS = "hosted-shown-vectors.txt.gz";
    private static final String CROWD_VECTORS = "hosted-crowd-vectors.txt.gz";
    /** The crowd round Sub: as many as its client's view holds, and one more that comes and goes. */
    private static final int CROWD = 254;
    private static final String WANDERER = "Crowdwander1";
    /** An item whose bubble the crowd shows, and a projectile's type. */
    private static final int BUBBLE = 10;
    private static final int SHOT = 1;

    /** One run: each step's digest, Sub's socket bytes or the link's, and Sub's view lists after it. */
    private record Run(List<SteppedWorld.Tick> ticks, List<byte[]> sub, List<int[][]> views, int seat, boolean notes) {}

    @org.junit.jupiter.params.ParameterizedTest
    @org.junit.jupiter.params.provider.EnumSource(SteppedWorld.Carrier.class)
    void the_engines_answers_of_the_others_are_what_the_client_is_shown(SteppedWorld.Carrier carrier, @TempDir Path dir) throws Exception {
        compare(run(dir.resolve("socket"), false, carrier), run(dir.resolve("seat"), true, carrier), VECTORS, 150, shown -> {
            assertTrue(shown.restores > 0, "a party member's hits restored, of the updates " + shown.types);
            assertTrue(shown.npcHits > 0, "an NPC's damage shown, of the updates " + shown.types);
        });
    }

    /**
     * The same, where the players crowd round Sub past what its client has room for (design §2, U101, U254, U255,
     * U256, U261): Sub coming among them in the tick every one of them has a bar, a bubble and a line or a projectile,
     * and its appearance moved, some stepping as they do so; a line again two ticks later; a player whose bar waits out
     * of view coming back while the bars are full. The seat's views checked on the server meanwhile, which keeps no
     * client's slots.
     */
    @Test
    void the_engines_answers_in_a_crowd_are_what_the_client_is_shown(@TempDir Path dir) throws Exception {
        compare(crowd(dir.resolve("socket"), false), crowd(dir.resolve("seat"), true), CROWD_VECTORS, 30, shown -> {
            assertTrue(shown.unknown > 0, "an appearance left for a later tick");
            assertTrue(shown.missing > 0, "a player in range kept out of the view");
        });
    }

    /**
     * Runs {@code socket} and {@code seat} held to each other and to {@code vectors}, what Sub's client was shown,
     * after {@code shows} holds what it was shown to the scenario.
     */
    private static void compare(Run socket, Run seat, String vectors, int steps, java.util.function.Consumer<Shown> shows) throws IOException {
        assertEquals(socket.ticks().size(), seat.ticks().size(), "the same steps");
        for (int k = 0; k < socket.ticks().size(); k++) {
            byte[] a = socket.ticks().get(k).digest();
            byte[] b = seat.ticks().get(k).digest();
            if (a != null && b != null) {
                assertEquals(SteppedWorld.digestOf(a), SteppedWorld.digestOf(b), "step " + k + ": the same world");
            }
        }
        StringBuilder out = new StringBuilder("# hosted shown vectors: HostedShownTest writes them, bot-lang-rs/engine's shown.rs and conformance.rs read them\n");
        out.append("seat ").append(seat.seat()).append('\n');
        Shown shown = new Shown();
        ViewRecords channel = new ViewRecords(socket);
        int checked = 0;
        for (int k = 0; k < socket.ticks().size(); k++) {
            out.append("link ").append(k).append(' ').append(HexFormat.of().formatHex(seat.sub().get(k))).append('\n');
            out.append("view ").append(k).append(' ').append(HexFormat.of().formatHex(channel.records(socket.sub().get(k)))).append('\n');
            shown.read(socket.sub().get(k));
            int[][] view = socket.views().get(k);
            String line = view == null ? shown.skip() : shown.line(view[0], view[3], view[1], view[2][0]);
            shown.missing += view == null ? 0 : view[4][0];
            checked += view == null ? 0 : 1;
            out.append("shown ").append(k).append(' ').append(line).append('\n');
        }
        String want = vectors(vectors);
        Path written = Path.of("build", vectors);
        if (!out.toString().equals(want)) {
            Files.createDirectories(written.getParent());
            try (var o = new GZIPOutputStream(Files.newOutputStream(written))) {
                o.write(out.toString().getBytes(StandardCharsets.UTF_8));
            }
        }
        assertTrue(checked > steps, "Sub in the world for " + checked + " steps");
        shows.accept(shown);
        if (!out.toString().equals(want)) {
            fail("what Sub is shown, or the link's bytes, differ from " + vectors + ": these are " + written.toAbsolutePath());
        }
    }

    private static String vectors(String name) throws IOException {
        try (InputStream in = HostedShownTest.class.getResourceAsStream("/fastrsc/server/" + name)) {
            if (in == null) {
                return "";
            }
            return new String(new GZIPInputStream(in).readAllBytes(), StandardCharsets.UTF_8);
        }
    }

    private Run run(Path dir, boolean hosted, SteppedWorld.Carrier carrier) throws Exception {
        List<SteppedWorld.Character> chars = List.of(new SteppedWorld.Character(SUB, 126, 652), new SteppedWorld.Character(MATE, 127, 652),
                new SteppedWorld.Character(FOE, 128, 653));
        List<int[][]> views = new ArrayList<>();
        try (SteppedWorld w = SteppedWorld.boot(dir, SEED, Map.of("want_parties", "true"), chars, carrier)) {
            w.login(SUB, hosted);
            w.login(MATE, false);
            w.login(FOE, false);
            int seat = hosted ? w.seat(SUB) : 0;
            Steps s = new Steps(w, views);
            s.idle(20);
            assertEquals(3, w.online().size(), "every client logged in");
            s.idle(2);
            // The party: Sub's, Mate invited and accepting, as the party menu's options make it.
            w.call(() -> {
                Parties parties = parties(w.server);
                Player sub = player(w, SUB);
                Player mate = player(w, MATE);
                parties.handle(sub, options(0, 0));
                parties.handle(sub, options(2, mate.index));
                parties.handle(mate, options(3, 0));
                assertTrue(sub.party != null && sub.party == mate.party, "a party of Sub and Mate");
                return null;
            });
            s.idle(3);
            // A staff member's edit of Foe's attack (LiveEdits' stat): its levels set, its appearance not sent.
            w.call(() -> {
                Player foe = player(w, FOE);
                foe.maxLevel[ATTACK] = 40;
                foe.level[ATTACK] = 40;
                // And its hits down one, none shown either, which the world's mirror takes its new combat level with.
                foe.level[SkillTable.HITS]--;
                return null;
            });
            s.idle(3);
            w.call(() -> {
                GameWorld world = w.server.world();
                Skulls.addSkull(world, player(w, FOE), 20 * 60_000L);
                return null;
            });
            s.idle(3);
            // Mate's hits down, until they restore: a party member's hits alone send no update packet
            // (GameStateUpdater.java:678-703), so Sub's client is shown nothing.
            w.call(() -> player(w, MATE).level[SkillTable.HITS] -= 3);
            long gap = -1;
            for (int i = 0; gap < 0; i++) {
                assertTrue(i < 300, "Mate's hits restored within 300 ticks");
                int before = w.call(() -> player(w, MATE).level[SkillTable.HITS]);
                long g = w.call(() -> sinceHitsRestored(w, MATE));
                s.idle(1);
                if (w.call(() -> player(w, MATE).level[SkillTable.HITS]) != before) {
                    gap = g;
                }
            }
            assertTrue(w.call(() -> player(w, MATE).party != null), "Mate in a party as its hits restore");
            // Down again, and the next restore with Foe's public chat in the same tick: the packet carries both.
            w.call(() -> player(w, MATE).level[SkillTable.HITS] -= 3);
            Sample chat = new Two().cipher("hello").sample(HostedDecoder.CHAT, 216);
            State chatParse = w.call(() -> parseState(w));
            for (int i = 0; ; i++) {
                assertTrue(i < 300, "Mate's hits restored again within 300 ticks");
                if (w.call(() -> sinceHitsRestored(w, MATE)) == gap) {
                    w.send(FOE, chat.kind(), chat.fields(), chat.opcode(), chat.payload(chatParse));
                    s.step(FOE);
                    break;
                }
                s.idle(1);
            }
            s.idle(3);
            // Foe fights the man nearest.
            int[] man = w.call(() -> nearestMan(w.server.world(), player(w, FOE)));
            State parse = w.call(() -> parseState(w));
            Sample walkTo = new Two().u16(man[1]).u16(man[2]).h8(0).sample(HostedDecoder.WALK_TO_ENTITY, 16);
            Sample attack = new Two().u16(man[0]).sample(HostedDecoder.NPC_ATTACK, 190);
            w.send(FOE, walkTo.kind(), walkTo.fields(), walkTo.opcode(), walkTo.payload(parse));
            w.send(FOE, attack.kind(), attack.fields(), attack.opcode(), attack.payload(parse));
            s.step(FOE);
            s.idle(30);
            // Foe walks out of Sub's view.
            int[] at = w.call(() -> new int[] {player(w, FOE).x, player(w, FOE).y});
            Sample walk = new Two().u16(at[0] + 20).u16(at[1]).h8(0).sample(HostedDecoder.WALK, 187);
            w.send(FOE, walk.kind(), walk.fields(), walk.opcode(), walk.payload(parse));
            s.step(FOE);
            s.idle(30);
            List<byte[]> sub = new ArrayList<>();
            for (int k = 0; k < w.ticks.size(); k++) {
                sub.add(hosted ? w.linkBytes.get(k) : ((SteppedWorld.SocketClient) w.client(SUB)).raw.get(k));
            }
            return new Run(List.copyOf(w.ticks), sub, views, seat, w.server.world().config.bank().wantBankNotes());
        }
    }

    /**
     * The crowd's run, Sub on a socket or a seat, the crowd on seats. Each of its states is one content sets: a hit's
     * damage update, a skill's bubble, a plugin's line to an NPC (longer than a player types) or a typed one, a spell's
     * projectile, an appearance moved.
     */
    private Run crowd(Path dir, boolean hosted) throws Exception {
        List<SteppedWorld.Character> chars = new ArrayList<>();
        // Sub out of the crowd's range and in the wanderer's, until it comes into the crowd's midst.
        chars.add(new SteppedWorld.Character(SUB, 150, 652));
        for (int k = 0; k < CROWD; k++) {
            chars.add(new SteppedWorld.Character(member(k), 120 + k % 13, 646 + k / 13 % 13));
        }
        chars.add(new SteppedWorld.Character(WANDERER, 140, 652));
        List<int[][]> views = new ArrayList<>();
        try (SteppedWorld w = SteppedWorld.boot(dir, SEED, Map.of(), chars)) {
            // The crowd first, its seats' joins the same in both runs whatever the tick's joins a socket's login takes.
            for (SteppedWorld.Character c : chars.subList(1, chars.size())) {
                w.login(c.name(), true, 0);
            }
            Steps s = new Steps(w, views);
            for (int i = 0; w.online().size() < chars.size() - 1; i++) {
                assertTrue(i < 60, "the crowd logged in within 60 ticks: " + w.online().size());
                s.idle(1);
            }
            w.login(SUB, hosted);
            int seat = hosted ? w.seat(SUB) : 0;
            if (hosted) {
                w.checkViews(SUB);
            }
            for (int i = 0; w.online().size() < chars.size(); i++) {
                assertTrue(i < 20, "Sub logged in within 20 ticks");
                s.idle(1);
            }
            s.idle(3);
            // The wanderer's bar alone, shown; then it steps away, out of Sub's view once Sub is in the crowd, the bar
            // waiting.
            w.call(() -> {
                player(w, WANDERER).damageUpdate = 1;
                return null;
            });
            s.idle(1);
            w.walk(WANDERER, 143, 652);
            s.step(WANDERER);
            s.idle(3);
            // Sub into the crowd's midst as everyone moves at once, a few of them stepping: each a bar, half of them a
            // bubble and a line, the others a projectile, each its appearance moved, more than one packet holds; then
            // back comes the wanderer.
            String line = "A".repeat(200);
            w.call(() -> {
                GameWorld world = w.server.world();
                Player sub = player(w, SUB);
                new fastrsc.server.player.Walking(world).teleport(sub, 126, 652, false);
                Npc npc = nearestNpc(world, sub);
                for (int k = 0; k < CROWD; k++) {
                    Player c = player(w, member(k));
                    c.damageUpdate = 1;
                    if (k % 2 == 0) {
                        c.actionBubble = BUBBLE;
                        c.chat = k % 3 == 0 ? Mob.ChatLine.typed("Line " + k + " " + "b".repeat(70), null, false)
                                : new Mob.ChatLine(line, npc, false, false);
                    } else {
                        c.projectile = new Mob.Projectile(k % 4 == 1 ? sub : player(w, member((k + 1) % CROWD)), SHOT);
                    }
                    c.appearanceChanged = true;
                }
                return null;
            });
            List<String> stepping = new ArrayList<>();
            for (int k = 0; k < 20; k++) {
                SteppedWorld.Character c = chars.get(1 + k * 11);
                w.walk(c.name(), c.x() + 1, c.y());
                stepping.add(c.name());
            }
            s.step(stepping.toArray(String[]::new));
            w.walk(WANDERER, 140, 652);
            // From here the wanderer is counted while in range and out of Sub's view.
            s = new Steps(w, views, List.of(WANDERER));
            s.step(WANDERER);
            // A line from everyone again, and the NPCs' to Sub, while the slots are full.
            w.call(() -> {
                Player sub = player(w, SUB);
                for (int k = 0; k < CROWD; k++) {
                    player(w, member(k)).chat = Mob.ChatLine.typed("Again " + k, null, false);
                }
                for (Npc n : sub.view.npcs()) {
                    n.chat = new Mob.ChatLine("To you " + n.index, sub, false, false);
                }
                return null;
            });
            s.idle(25);
            List<byte[]> sub = new ArrayList<>();
            // Sub's socket keeps the ticks from its connection on.
            List<byte[]> raw = hosted ? List.of() : ((SteppedWorld.SocketClient) w.client(SUB)).raw;
            int before = w.ticks.size() - raw.size();
            for (int k = 0; k < w.ticks.size(); k++) {
                sub.add(hosted ? w.linkBytes.get(k) : k < before ? new byte[0] : raw.get(k - before));
            }
            return new Run(List.copyOf(w.ticks), sub, views, seat, w.server.world().config.bank().wantBankNotes());
        }
    }

    private static String member(int k) {
        return "Crowdmemb" + String.format("%03d", k);
    }

    /** The NPC nearest {@code p}. */
    private static Npc nearestNpc(GameWorld world, Player p) {
        Npc best = null;
        int bestD = Integer.MAX_VALUE;
        for (Npc n : world.npcs) {
            if (n != null && !n.removed) {
                int d = Math.max(Math.abs(n.x - p.x), Math.abs(n.y - p.y));
                if (d < bestD) {
                    bestD = d;
                    best = n;
                }
            }
        }
        assertTrue(best != null, "an NPC in the world");
        return best;
    }

    /** The steps of a run, each heartbeating every client that sends nothing else, Sub's view lists kept after it. */
    private record Steps(SteppedWorld w, List<int[][]> views, List<String> crowd) {

        Steps(SteppedWorld w, List<int[][]> views) {
            this(w, views, List.of());
        }

        void idle(int n) throws Exception {
            for (int i = 0; i < n; i++) {
                step();
            }
        }

        void step(String... sent) throws Exception {
            List<String> busy = List.of(sent);
            for (String name : w.online().values()) {
                if (!busy.contains(name)) {
                    w.heartbeat(name);
                }
            }
            w.step();
            views.add(w.call(() -> {
                Player p = player(w, SUB);
                if (p == null || !p.loggedIn) {
                    return null;
                }
                List<Integer> players = new ArrayList<>();
                List<Integer> ids = new ArrayList<>();
                for (Player o : p.view.players()) {
                    players.add(o.index);
                    ids.add(Long.hashCode(o.usernameHash));
                }
                List<Integer> npcs = new ArrayList<>();
                for (Npc n : p.view.npcs()) {
                    npcs.add(n.index);
                }
                // The players in range its view does not hold: those whose overheads wait for room (U254).
                int out = 0;
                for (String name : crowd) {
                    Player o = player(w, name);
                    if (o != null && o.loggedIn && Math.max(Math.abs(o.x - p.x), Math.abs(o.y - p.y)) <= 15 && !players.contains(o.index)) {
                        out++;
                    }
                }
                return new int[][] {players.stream().mapToInt(Integer::intValue).toArray(),
                        npcs.stream().mapToInt(Integer::intValue).toArray(), {p.index}, ids.stream().mapToInt(Integer::intValue).toArray(), {out}};
            }));
        }
    }

    private static State parseState(SteppedWorld w) {
        var c = w.server.world().config;
        return new State(true, false, c.bank().wantBankNotes(), c.custom().wantDropX(), c.custom().wantEquipmentTab());
    }

    /** The game time since {@code name}'s hits cycle last came round. */
    private static long sinceHitsRestored(SteppedWorld w, String name) throws ReflectiveOperationException {
        java.lang.reflect.Field f = fastrsc.server.player.PlayerStatRestore.class.getDeclaredField("lastHitRestoration");
        f.setAccessible(true);
        Player p = player(w, name);
        return w.server.world().gameTime() - f.getLong(p.statRestore);
    }

    private static Inbound.Options options(int value, int id) {
        return new Inbound.Options(Inbound.Op.INTERFACE_OPTIONS, 0, value, 0, 0, 0, 0, null, id, 0, 0, null, null, null);
    }

    private static Parties parties(GameServer server) throws Exception {
        java.lang.reflect.Field f = GameServer.class.getDeclaredField("playerTick");
        f.setAccessible(true);
        return ((fastrsc.server.player.PlayerTick) f.get(server)).packets().parties;
    }

    private static Player player(SteppedWorld w, String name) {
        return w.server.world().onlinePlayer.apply(fastrsc.server.login.Logins.usernameToHash(name));
    }

    /** The man nearest {@code p}: its index and tile. */
    private static int[] nearestMan(GameWorld world, Player p) {
        Npc best = null;
        int bestD = Integer.MAX_VALUE;
        for (Npc n : world.npcs) {
            if (n != null && n.id == MAN && !n.removed) {
                int d = Math.max(Math.abs(n.x - p.x), Math.abs(n.y - p.y));
                if (d < bestD) {
                    bestD = d;
                    best = n;
                }
            }
        }
        assertTrue(best != null && bestD < 12, "a man near Foe");
        return new int[] {best.index, best.x, best.y};
    }

    /**
     * The VIEW records a hosted-family channel of Sub is written each step (docs/self-hosted-bots.md §3.3): its socket
     * twin's view updates, written by {@link HostedView} as the channel's are, for a bot of every interest. The engine's
     * conformance test plays them, with the seat's other records, through its channel world.
     */
    private static final class ViewRecords {
        private final int index;
        private final boolean notes;
        private boolean answered;

        ViewRecords(Run socket) {
            int sub = -1;
            for (int[][] v : socket.views()) {
                if (v != null) {
                    sub = v[2][0];
                    break;
                }
            }
            this.index = sub;
            this.notes = socket.notes();
        }

        /** A step's socket bytes: their view updates, as records. */
        byte[] records(byte[] b) {
            if (b.length == 0) {
                return b;
            }
            int from = 0;
            if (!answered) {
                // The login's one-byte answer comes before its frames.
                from = 1;
                answered = true;
            }
            ByteArrayOutputStream view = new ByteArrayOutputStream();
            for (HostedFacts.Frame f : HostedFacts.frames(b, from, b.length)) {
                if (VIEW_UPDATES.contains(f.op())) {
                    int size = 3 + f.body().length;
                    view.write(size >> 8);
                    view.write(size);
                    view.write(f.op());
                    view.writeBytes(f.body());
                }
            }
            fastrsc.server.protocol.Outbox o = new fastrsc.server.protocol.Outbox();
            o.plain(fastrsc.server.protocol.Codecs.Framing.CUSTOM, HostedGenerator.of(HostedGenerator.ALL));
            HostedView.write(view.toByteArray(), o, HostedGenerator.ALL, index, notes);
            return o.take();
        }
    }

    /** The custom client's view updates, which a hosted-family channel is written as VIEW records. */
    private static final java.util.Set<Integer> VIEW_UPDATES = java.util.Set.of(191, 79, 234, 104, 48, 91, 99, 211, 213);

    /**
     * What the custom client knows of the mobs round it, read off its packets as it reads them (the lab's
     * {@code world/own/client.ts}): each player's last appearance and last hits by index, each NPC's last damage, its
     * party window's names.
     */
    private static final class Shown {
        /** By index: name, combat level, skull. */
        final Map<Integer, Object[]> looks = new HashMap<>();
        /**
         * The players whose appearance came in the tick's packets; and by index, whom of the view's an appearance was sent
         * of since the view held it, by its name's hash's {@code hashCode}.
         */
        final java.util.Set<Integer> lookedNow = new java.util.HashSet<>();
        final Map<Integer, Integer> looked = new HashMap<>();
        /** The tick's chat entries: a player's index, type and text; an NPC's index, recipient and text. */
        final List<Object[]> chats = new ArrayList<>();
        final List<Object[]> npcChats = new ArrayList<>();
        /** By index: hits and max hits, of those its view holds. */
        final Map<Integer, int[]> playerHits = new HashMap<>();
        final Map<Integer, int[]> npcHitsOf = new HashMap<>();
        final TreeSet<String> party = new TreeSet<>();
        boolean answered;
        int restores;
        int npcHits;
        /** The players in view whose appearance was not sent yet, and those in range kept out of the view, over the run. */
        int unknown;
        int missing;
        /** Each update's count, by its packet and type. */
        final TreeMap<String, Integer> types = new TreeMap<>();

        void read(byte[] b) {
            if (b.length == 0) {
                return;
            }
            int from = 0;
            if (!answered) {
                // The login's one-byte answer comes before its frames.
                from = 1;
                answered = true;
            }
            for (HostedFacts.Frame f : HostedFacts.frames(b, from, b.length)) {
                In r = new In(f.body());
                switch (f.op()) {
                    case 234 -> players(r);
                    case 104 -> npcs(r);
                    case 116 -> {
                        int action = r.u8();
                        if (action == 0) {
                            r.line();
                            r.u8();
                            party.clear();
                            for (int n = r.u8(); n > 0; n--) {
                                party.add(r.line().toLowerCase(java.util.Locale.ROOT));
                                r.at += 11 + 8;
                            }
                        } else if (action == 1) {
                            party.clear();
                        }
                    }
                    default -> {}
                }
            }
        }

        private void players(In r) {
            for (int n = r.u16(); n > 0; n--) {
                int index = r.u16();
                int type = r.u8();
                types.merge("234/" + type, 1, Integer::sum);
                switch (type) {
                    case 0 -> r.u16();
                    case 1 -> {
                        r.i32();
                        chats.add(new Object[] {index, 1, r.line()});
                    }
                    case 6 -> chats.add(new Object[] {index, 6, r.line()});
                    case 7 -> {
                        r.i32();
                        r.u8();
                        r.u8();
                        chats.add(new Object[] {index, 7, r.line()});
                    }
                    case 2 -> {
                        r.u8();
                        playerHits.put(index, new int[] {r.u8(), r.u8()});
                    }
                    case 3, 4 -> {
                        r.u16();
                        r.u16();
                    }
                    case 5 -> {
                        String name = r.line();
                        int worn = r.u8();
                        r.at += 2 * worn + 4;
                        int combat = r.u8();
                        int skull = r.u8();
                        if (r.u8() != 0) {
                            r.line();
                        }
                        r.at += 3 + 4;
                        looks.put(index, new Object[] {name, combat, skull});
                        lookedNow.add(index);
                    }
                    case 9 -> {
                        playerHits.put(index, new int[] {r.u8(), r.u8()});
                        restores++;
                    }
                    default -> throw new IllegalArgumentException("a player update of type " + type);
                }
            }
        }

        private void npcs(In r) {
            for (int n = r.u16(); n > 0; n--) {
                int index = r.u16();
                int type = r.u8();
                types.merge("104/" + type, 1, Integer::sum);
                switch (type) {
                    case 1 -> npcChats.add(new Object[] {index, r.u16(), r.line()});
                    case 2 -> {
                        r.u8();
                        npcHitsOf.put(index, new int[] {r.u8(), r.u8()});
                        npcHits++;
                    }
                    case 3, 4 -> {
                        r.u16();
                        r.u16();
                    }
                    default -> throw new IllegalArgumentException("an NPC update of type " + type);
                }
            }
        }

        /** A tick out of the world: what came in it, none of it in a view. */
        String skip() {
            lookedNow.clear();
            chats.clear();
            npcChats.clear();
            return "-";
        }

        /**
         * The tick's line, its view lists {@code players} (their names' hashes' {@code hashCode}s {@code ids}) and {@code npcs} and its own index {@code me}: its own
         * combat level, then each player by index, {@code index:name:combat:skull:hits/max:mate} ({@code -} for hits
         * none was shown, {@code index:?} for one whose appearance it was not sent since its view held it), then
         * each NPC, {@code index:hits/max}; then the lines the lab's client shows of the tick's chat, a player's
         * {@code name:text}, an NPC's {@code #index:text}, in their order: a player's public line, the viewer's own
         * line to someone, an NPC's line to the viewer (seen.rs's {@code lines}). A player out of view is forgotten
         * its hits.
         */
        String line(int[] players, int[] ids, int[] npcs, int me) {
            TreeMap<Integer, String> ps = new TreeMap<>();
            Map<Integer, Integer> held = new HashMap<>();
            for (int k = 0; k < players.length; k++) {
                held.put(players[k], ids[k]);
            }
            playerHits.keySet().retainAll(held.keySet());
            looked.entrySet().removeIf(e -> !e.getValue().equals(held.get(e.getKey())));
            for (int i : lookedNow) {
                if (held.containsKey(i)) {
                    looked.put(i, held.get(i));
                }
            }
            lookedNow.clear();
            for (int i : players) {
                Object[] look = looks.get(i);
                if (look == null || !looked.containsKey(i)) {
                    ps.put(i, i + ":?");
                    unknown++;
                    continue;
                }
                int[] h = playerHits.get(i);
                boolean mate = party.contains(((String) look[0]).toLowerCase(java.util.Locale.ROOT));
                ps.put(i, i + ":" + look[0] + ":" + look[1] + ":" + look[2] + ":" + (h == null ? "-" : h[0] + "/" + h[1]) + ":"
                        + (mate ? 1 : 0));
            }
            TreeMap<Integer, String> ns = new TreeMap<>();
            for (int i : npcs) {
                int[] h = npcHitsOf.get(i);
                ns.put(i, i + ":" + (h == null ? "-" : h[0] + "/" + h[1]));
            }
            List<String> said = new ArrayList<>();
            for (Object[] c : chats) {
                int i = (Integer) c[0];
                int type = (Integer) c[1];
                if (type == 1 || type == 6 && i == me) {
                    Object[] look = looks.get(i);
                    said.add((look == null ? "" : look[0]) + ":" + c[2]);
                }
            }
            for (Object[] c : npcChats) {
                if ((Integer) c[1] == me) {
                    said.add("#" + c[0] + ":" + c[2]);
                }
            }
            chats.clear();
            npcChats.clear();
            Object[] own = looks.get(me);
            return "own " + (own == null ? "-" : own[1]) + " players " + String.join(" ", ps.values()) + " npcs " + String.join(" ", ns.values())
                    + " said " + String.join("|", said);
        }
    }

    private static final class In {
        final byte[] b;
        int at;

        In(byte[] b) {
            this.b = b;
        }

        int u8() {
            return b[at++] & 0xFF;
        }

        int u16() {
            return u8() << 8 | u8();
        }

        int i32() {
            return u16() << 16 | u16();
        }

        String line() {
            ByteArrayOutputStream o = new ByteArrayOutputStream();
            for (int c; (c = u8()) != 10; ) {
                o.write(c);
            }
            return o.toString(StandardCharsets.UTF_8);
        }
    }
}
