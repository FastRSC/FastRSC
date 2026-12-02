package fastrsc.server.view;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ChatCipher;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Outbox;
import fastrsc.server.protocol.ViewGenerator;
import fastrsc.server.protocol.ViewGenerators;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.ValueSource;

/**
 * A player update fits the client's buffer, with full names, a deliberate deviation (design §2, U101, U102): upstream
 * writes every appearance a tick needs into one SEND_UPDATE_PLAYERS (GameStateUpdater.java:831-833), which crashes a
 * 235 client past its 5,000 bytes, and cuts other players' second names to one letter in a packet of 65 or more
 * (:849-853). Runs only with {@code -Dfastrsc.dataRoot}.
 */
class PlayerUpdateBoundTest {

    private static final int SEND_UPDATE_PLAYERS = 234;
    private static final ClientProfile R235 = ClientProfile.of(235, ClientProfile.LoginLimits.NONE, false);

    /** A crowd of {@code n} 235 players with twelve-letter names, about the viewer's tile, and the viewer logging in. */
    private static List<Player> crowd(GameWorld world, int n) {
        List<Player> players = new ArrayList<>();
        Player viewer = TestWorld.player(world, "viewer", 0, 120, 648);
        viewer.profile = R235;
        players.add(viewer);
        for (int i = 1; i <= n; i++) {
            Player p = TestWorld.player(world, String.format("crowdplay%03d", i), i, 117 + i % 7, 645 + i / 7 % 7);
            p.profile = R235;
            players.add(p);
        }
        return players;
    }

    /** One tick's view for {@code viewer}: its frames, each the opcode and the payload. */
    private static List<byte[]> tick(ViewUpdater view, Player viewer) {
        view.startUpdates();
        view.sendUpdatePackets(viewer);
        viewer.appearanceChanged = false;
        return frames(viewer.out);
    }

    /** The frames of an outbox in the custom framing (a u16 of the frame's own size, the opcode, the payload). */
    private static List<byte[]> frames(Outbox o) {
        byte[] b = o.take();
        List<byte[]> out = new ArrayList<>();
        for (int at = 0; at < b.length; ) {
            int size = (b[at] & 0xFF) << 8 | b[at + 1] & 0xFF;
            byte[] frame = new byte[size - 2];
            System.arraycopy(b, at + 2, frame, 0, size - 2);
            out.add(frame);
            at += size;
        }
        return out;
    }

    /** The one line the tests' players say. */
    private static final String LINE = "Selling lobsters";

    /** A 235 SEND_UPDATE_PLAYERS entry: its index and type, and an appearance's two names. */
    private record Entry(int index, int type, String name, String second) {}

    /** A 235 SEND_UPDATE_PLAYERS of bubbles, the tests' chat line and appearances. */
    private static List<Entry> entries(byte[] frame) {
        List<Entry> out = new ArrayList<>();
        int count = (frame[1] & 0xFF) << 8 | frame[2] & 0xFF;
        int at = 3;
        for (int i = 0; i < count; i++) {
            int index = (frame[at] & 0xFF) << 8 | frame[at + 1] & 0xFF;
            int type = frame[at + 2];
            at += 3;
            switch (type) {
                case 0 -> {
                    at += 2;
                    out.add(new Entry(index, type, null, null));
                }
                case 1 -> {
                    at += 1 + ChatCipher.encode(LINE).length;
                    out.add(new Entry(index, type, null, null));
                }
                case 5 -> {
                    at += 2;
                    int end = zeroQuotedEnd(frame, at);
                    String name = new String(frame, at + 1, end - at - 2, StandardCharsets.UTF_8);
                    at = end;
                    end = zeroQuotedEnd(frame, at);
                    String second = new String(frame, at + 1, end - at - 2, StandardCharsets.UTF_8);
                    at = end;
                    at += 1 + (frame[at] & 0xFF) + 6;
                    out.add(new Entry(index, type, name, second));
                }
                default -> throw new AssertionError("an entry of type " + type);
            }
        }
        assertEquals(frame.length, at, "the packet ends after its count of entries");
        return out;
    }

    /** The tick's SEND_UPDATE_PLAYERS entries, in order; every frame within the 235 client's buffer. */
    private static List<Entry> updates(List<byte[]> frames) {
        List<Entry> out = new ArrayList<>();
        for (byte[] f : frames) {
            assertTrue(f.length <= 5000, "a packet of " + f.length + " bytes passes the client's buffer, opcode " + (f[0] & 0xFF));
            if ((f[0] & 0xFF) == SEND_UPDATE_PLAYERS) {
                out.addAll(entries(f));
            }
        }
        return out;
    }

    private static int zeroQuotedEnd(byte[] b, int at) {
        assertEquals(0, b[at]);
        int i = at + 1;
        while (b[i] != 0) {
            i++;
        }
        return i + 1;
    }

    /** The indices whose appearances the tick's player updates showed, in order; every frame within the buffer. */
    private static List<Integer> shown(List<byte[]> frames) {
        List<Integer> out = new ArrayList<>();
        for (Entry e : updates(frames)) {
            if (e.type() == 5) {
                out.add(e.index());
            }
        }
        return out;
    }

    @Test
    void a_login_into_a_crowd_of_200_is_sent_over_several_ticks_within_the_buffer() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        List<Player> players = crowd(world, 200);
        Player viewer = players.get(0);
        ViewUpdater view = new ViewUpdater(world);

        List<Integer> first = shown(tick(view, viewer));
        assertEquals(200, viewer.view.players.size(), "the whole crowd in view at once");
        assertTrue(first.size() < 201, "the login's appearances do not all fit one packet: " + first.size());
        assertEquals(0, first.get(0), "the viewer's own appearance first");

        List<Integer> all = new ArrayList<>(first);
        for (int t = 0; t < 5 && all.size() < 201; t++) {
            List<Integer> next = shown(tick(view, viewer));
            assertTrue(!next.isEmpty(), "the waiting appearances go in the next tick");
            all.addAll(next);
        }
        assertEquals(201, all.size(), "every appearance sent once");
        assertEquals(201, all.stream().distinct().count(), "every appearance sent once: " + all);
        assertEquals(List.of(), shown(tick(view, viewer)), "nothing left after");
    }

    @Test
    void appearances_left_out_go_first_next_tick_in_their_order() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        List<Player> players = crowd(world, 200);
        Player viewer = players.get(0);
        ViewUpdater view = new ViewUpdater(world);

        List<Integer> first = shown(tick(view, viewer));
        List<Integer> order = new ArrayList<>();
        viewer.view.players.forEach(p -> order.add(p.index));
        int sent = first.size() - 1;
        assertEquals(order.subList(0, sent), first.subList(1, first.size()), "the view's order, the viewer's own first");
        List<Integer> waiting = new ArrayList<>(order.subList(sent, order.size()));

        // One sent changes its appearance; one waiting leaves the view and is forgotten.
        Player changed = players.get(order.get(0));
        changed.appearanceId++;
        Player leaving = players.get(waiting.get(3));
        leaving.loggedIn = false;
        waiting.remove(Integer.valueOf(leaving.index));
        List<Integer> expected = new ArrayList<>(waiting);
        expected.add(changed.index);

        List<Integer> later = new ArrayList<>();
        for (int t = 0; t < 5 && later.size() < expected.size(); t++) {
            later.addAll(shown(tick(view, viewer)));
        }
        assertEquals(expected, later, "those waiting first, in their order, then the change");
    }

    @Test
    void every_second_name_is_whole_in_a_packet_of_65_or_more() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        List<Player> players = crowd(world, 80);
        Player viewer = players.get(0);
        ViewUpdater view = new ViewUpdater(world);

        List<byte[]> frames = tick(view, viewer);
        assertEquals(1, frames.stream().filter(f -> (f[0] & 0xFF) == SEND_UPDATE_PLAYERS).count(), "one packet");
        List<Entry> sent = updates(frames);
        assertEquals(81, sent.size(), "81 appearances");
        for (Entry a : sent) {
            String name = players.get(a.index()).username;
            assertEquals(name, a.name());
            assertEquals(name, a.second(), "the second name whole");
        }
    }

    /**
     * A player far down the view's order who speaks, and one who shows a bubble, in the tick the viewer logs in among them:
     * both appearances go in that tick, the speaker's ahead of its line, though the crowd's do not all fit; the rest wait
     * in the view's order.
     */
    @Test
    void a_speaker_far_down_a_crowd_login_is_named_in_the_login_tick() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        List<Player> players = crowd(world, 200);
        Player viewer = players.get(0);
        Player speaker = players.get(200);
        speaker.chat = Mob.ChatLine.typed(LINE, null, false);
        Player bubbler = players.get(199);
        bubbler.actionBubble = 10;
        ViewUpdater view = new ViewUpdater(world);

        List<Entry> first = updates(tick(view, viewer));
        speaker.chat = null;
        bubbler.actionBubble = -1;
        List<Integer> order = new ArrayList<>();
        viewer.view.players.forEach(p -> order.add(p.index));
        assertTrue(order.indexOf(speaker.index) >= 190 && order.indexOf(bubbler.index) >= 190, "both far down the view: " + order);

        int appearance = -1;
        int line = -1;
        List<Integer> shown = new ArrayList<>();
        for (int i = 0; i < first.size(); i++) {
            Entry e = first.get(i);
            if (e.type() == 5) {
                shown.add(e.index());
                if (e.index() == speaker.index) {
                    appearance = i;
                }
            } else if (e.type() == 1) {
                line = i;
            }
        }
        assertTrue(shown.size() < 201, "the crowd's appearances do not all fit");
        assertTrue(appearance >= 0 && appearance < line, "the speaker's appearance in the login tick, ahead of its line");
        assertTrue(shown.contains(bubbler.index), "the bubble's player's appearance in the login tick");

        List<Integer> waiting = new ArrayList<>(order);
        waiting.removeAll(shown);
        List<Integer> later = new ArrayList<>();
        for (int t = 0; t < 5 && later.size() < waiting.size(); t++) {
            later.addAll(shown(tick(view, viewer)));
        }
        assertEquals(waiting, later, "the rest in the view's order");
    }

    /**
     * The tick's other updates keep their room after the appearances (design §2, U103): when appearances still wait, five
     * players already shown speak, and their lines go in the same packet as the appearances that fit, after them.
     */
    @Test
    void lines_after_waiting_appearances_keep_their_room_in_the_packet() throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        List<Player> players = crowd(world, 200);
        Player viewer = players.get(0);
        ViewUpdater view = new ViewUpdater(world);
        List<Integer> first = shown(tick(view, viewer));
        assertTrue(first.size() < 201, "appearances wait");
        List<Player> speakers = new ArrayList<>();
        for (int index : first.subList(1, 6)) {
            Player s = players.get(index);
            s.chat = Mob.ChatLine.typed(LINE, null, false);
            speakers.add(s);
        }

        List<byte[]> frames = tick(view, viewer);
        speakers.forEach(s -> s.chat = null);
        assertEquals(1, frames.stream().filter(f -> (f[0] & 0xFF) == SEND_UPDATE_PLAYERS).count(), "one packet");
        List<Entry> second = updates(frames);
        int lines = 0;
        int lastAppearance = -1;
        int firstLine = Integer.MAX_VALUE;
        for (int i = 0; i < second.size(); i++) {
            if (second.get(i).type() == 1) {
                lines++;
                firstLine = Math.min(firstLine, i);
            } else if (second.get(i).type() == 5) {
                lastAppearance = i;
            }
        }
        assertEquals(5, lines, "every line in the tick");
        assertTrue(lastAppearance > 0 && lastAppearance < firstLine, "every appearance before the lines");
    }

    /**
     * Each family's generator, handed a crowd's appearances, among them a speaker's and a bubble's at the end, keeps every
     * packet within its client's buffer, sends those two in the tick, and gives back the others left out, in order.
     */
    @ParameterizedTest
    @ValueSource(ints = {38, 69, 115, 140, 177, 196, 198, 199, 201, 202, 203, 235, 10010})
    void every_family_keeps_within_its_clients_buffer(int version) throws Exception {
        GameWorld world = TestWorld.of("uranium.conf");
        ClientProfile profile = ClientProfile.of(version, ClientProfile.LoginLimits.NONE, false);
        List<Player> players = crowd(world, 254);
        Player viewer = players.get(0);
        viewer.profile = profile;
        Player speaker = players.get(254);
        speaker.chat = Mob.ChatLine.typed(LINE, null, false);
        Player bubbler = players.get(253);
        bubbler.actionBubble = 10;
        ViewGenerator g = new ViewGenerators(world).of(profile);
        world.viewEpoch++;
        ViewGenerator.PlayerUpdates u = new ViewGenerator.PlayerUpdates();
        u.chats.add(speaker);
        u.bubbles.add(bubbler);
        u.appearances.addAll(players);
        u.firstAppearances.addAll(players.subList(1, players.size()));
        Outbox o = new Outbox();
        g.playerUpdates(o, viewer, u);

        int counted = 0;
        for (byte[] f : frames(o)) {
            assertTrue(f.length <= profile.maxPacketLength(), version + ": a packet of " + f.length + " bytes");
            counted += (f[1] & 0xFF) << 8 | f[2] & 0xFF;
        }
        assertEquals(u.count() - u.deferred.size(), counted, version + ": the counts are the entries written");
        List<Player> expected = new ArrayList<>();
        if (!u.deferred.isEmpty()) {
            expected.addAll(players.subList(players.indexOf(u.deferred.get(0)), players.size()));
            expected.remove(speaker);
            expected.remove(bubbler);
        }
        assertEquals(expected, u.deferred, version + ": the rest given back in order, the speaker's and the bubble's sent");
        if (profile.maxPacketLength() == 5000) {
            assertTrue(!u.deferred.isEmpty(), version + ": 255 appearances do not fit 5,000 bytes");
        }
    }
}
