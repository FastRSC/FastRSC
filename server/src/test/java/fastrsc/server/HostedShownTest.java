package fastrsc.server;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;
import static org.junit.jupiter.api.Assertions.fail;

import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.player.Parties;
import fastrsc.server.player.Skulls;
import fastrsc.server.protocol.HostedCommandSamples.Sample;
import fastrsc.server.protocol.HostedCommandSamples.State;
import fastrsc.server.protocol.HostedCommandSamples.Two;
import fastrsc.server.protocol.HostedDecoder;
import fastrsc.server.protocol.HostedFacts;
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

    /** One run: each step's digest, Sub's socket bytes or the link's, and Sub's view lists after it. */
    private record Run(List<SteppedWorld.Tick> ticks, List<byte[]> sub, List<int[][]> views, int seat) {}

    @Test
    void the_engines_answers_of_the_others_are_what_the_client_is_shown(@TempDir Path dir) throws Exception {
        Run socket = run(dir.resolve("socket"), false);
        Run seat = run(dir.resolve("seat"), true);
        assertEquals(socket.ticks().size(), seat.ticks().size(), "the same steps");
        for (int k = 0; k < socket.ticks().size(); k++) {
            byte[] a = socket.ticks().get(k).digest();
            byte[] b = seat.ticks().get(k).digest();
            if (a != null && b != null) {
                assertEquals(SteppedWorld.digestOf(a), SteppedWorld.digestOf(b), "step " + k + ": the same world");
            }
        }
        StringBuilder out = new StringBuilder("# hosted shown vectors: HostedShownTest writes them, bot-lang-rs/engine's fleet.rs reads them\n");
        out.append("seat ").append(seat.seat()).append('\n');
        Shown shown = new Shown();
        int checked = 0;
        for (int k = 0; k < socket.ticks().size(); k++) {
            out.append("link ").append(k).append(' ').append(HexFormat.of().formatHex(seat.sub().get(k))).append('\n');
            shown.read(socket.sub().get(k));
            int[][] view = socket.views().get(k);
            String line = view == null ? "-" : shown.line(view[0], view[1], view[2][0]);
            checked += view == null ? 0 : 1;
            out.append("shown ").append(k).append(' ').append(line).append('\n');
        }
        String want = vectors();
        Path written = Path.of("build", VECTORS);
        if (!out.toString().equals(want)) {
            Files.createDirectories(written.getParent());
            try (var o = new GZIPOutputStream(Files.newOutputStream(written))) {
                o.write(out.toString().getBytes(StandardCharsets.UTF_8));
            }
        }
        assertTrue(checked > 150, "Sub in the world for " + checked + " steps");
        assertTrue(shown.restores > 0, "a party member's hits restored, of the updates " + shown.types);
        assertTrue(shown.npcHits > 0, "an NPC's damage shown, of the updates " + shown.types);
        if (!out.toString().equals(want)) {
            fail("what Sub is shown, or the link's bytes, differ from " + VECTORS + ": these are " + written.toAbsolutePath());
        }
    }

    private static String vectors() throws IOException {
        try (InputStream in = HostedShownTest.class.getResourceAsStream("/fastrsc/server/" + VECTORS)) {
            if (in == null) {
                return "";
            }
            return new String(new GZIPInputStream(in).readAllBytes(), StandardCharsets.UTF_8);
        }
    }

    private Run run(Path dir, boolean hosted) throws Exception {
        List<SteppedWorld.Character> chars = List.of(new SteppedWorld.Character(SUB, 126, 652), new SteppedWorld.Character(MATE, 127, 652),
                new SteppedWorld.Character(FOE, 128, 653));
        List<int[][]> views = new ArrayList<>();
        try (SteppedWorld w = SteppedWorld.boot(dir, SEED, Map.of("want_parties", "true"), chars)) {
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
            return new Run(List.copyOf(w.ticks), sub, views, seat);
        }
    }

    /** The steps of a run, each heartbeating every client that sends nothing else, Sub's view lists kept after it. */
    private record Steps(SteppedWorld w, List<int[][]> views) {

        void idle(int n) throws Exception {
            for (int i = 0; i < n; i++) {
                step(null);
            }
        }

        void step(String sent) throws Exception {
            for (String name : w.online().values()) {
                if (!name.equals(sent)) {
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
                for (Player o : p.view.players()) {
                    players.add(o.index);
                }
                List<Integer> npcs = new ArrayList<>();
                for (Npc n : p.view.npcs()) {
                    npcs.add(n.index);
                }
                return new int[][] {players.stream().mapToInt(Integer::intValue).toArray(),
                        npcs.stream().mapToInt(Integer::intValue).toArray(), {p.index}};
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
     * What the custom client knows of the mobs round it, read off its packets as it reads them (the lab's
     * {@code world/own/client.ts}): each player's last appearance and last hits by index, each NPC's last damage, its
     * party window's names.
     */
    private static final class Shown {
        /** By index: name, combat level, skull. */
        final Map<Integer, Object[]> looks = new HashMap<>();
        /** By index: hits and max hits, of those its view holds. */
        final Map<Integer, int[]> playerHits = new HashMap<>();
        final Map<Integer, int[]> npcHitsOf = new HashMap<>();
        final TreeSet<String> party = new TreeSet<>();
        boolean answered;
        int restores;
        int npcHits;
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
                        r.line();
                    }
                    case 6 -> r.line();
                    case 7 -> {
                        r.i32();
                        r.u8();
                        r.u8();
                        r.line();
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
                    case 1 -> {
                        r.u16();
                        r.line();
                    }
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

        /**
         * The tick's line, its view lists {@code players} and {@code npcs} and its own index {@code me}: its own
         * combat level, then each player by index, {@code index:name:combat:skull:hits/max:mate} ({@code -} for hits
         * none was shown), then each NPC, {@code index:hits/max}. A player out of view is forgotten its hits.
         */
        String line(int[] players, int[] npcs, int me) {
            TreeMap<Integer, String> ps = new TreeMap<>();
            java.util.Set<Integer> held = new java.util.HashSet<>();
            for (int i : players) {
                held.add(i);
            }
            playerHits.keySet().retainAll(held);
            for (int i : players) {
                Object[] look = looks.get(i);
                if (look == null) {
                    throw new IllegalStateException("player " + i + " in view, no appearance shown");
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
            Object[] own = looks.get(me);
            return "own " + (own == null ? "-" : own[1]) + " players " + String.join(" ", ps.values()) + " npcs " + String.join(" ", ns.values());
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
