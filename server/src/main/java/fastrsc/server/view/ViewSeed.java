package fastrsc.server.view;

import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Npc;
import fastrsc.server.model.WorldObject;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.ClientProfile;
import fastrsc.server.protocol.Codecs;
import fastrsc.server.protocol.Generator;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbox;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;
import java.util.List;

/**
 * A map link's owner seed (docs/2026-11-24-world-map.md §7.5): what a player's client holds after the tick its bytes
 * follow, from the player's {@link PlayerView} and its panels' and screens' packets, and how its stream reads, so the page
 * can take the stream up from it.
 * Game thread, at the tick's cleanup. A deliberate deviation (design §2, D-map-link).
 *
 * <p>Varints ({@code uv}) are unsigned LEB128, {@code zz} zigzag in one, {@code str} a varint length then UTF-8. Tiles
 * past the viewer's own are offsets from it.
 *
 * <pre>
 * u8 format (3), uv version, u8 family (ClientProfile.Family's ordinal), u8 view distance, u8 flags (1: a custom
 * client's ground items carry a noted byte)
 * the layout (Codecs.StreamLayout): u8 framing, u8 view, u8 × 12 opcodes, u8 own x bits, u8 NPC index bits,
 *   u8 NPC id bits, u8 player chat code, u8 NPC chat code
 * self: uv index, uv x, uv y, u8 sprite, look
 * uv players, each: uv index, zz dx, zz dy, u8 sprite, u8 known (1 when the client was sent its appearance), look if known
 * uv NPCs, each: uv index (the client's), zz dx, zz dy, u8 sprite, uv id
 * uv ground items, each: zz dx, zz dy, uv id, u8 noted
 * uv scenery, each: zz dx, zz dy, uv id, u8 direction
 * uv boundaries, each: zz dx, zz dy, uv id, u8 direction
 * uv state opcodes, each: u8 the family's opcode, u8 the custom client's (the record's, Outbound.opcode) of a packet
 *   the client state reads ({@link #STATE}) that the family is sent
 * uv state length, then that many bytes: the client state (fastrsc.server.player.ClientState), the packets the client
 *   was sent for its panels and open screens, in the stream's framing, opcodes in the clear, as its outbox writes them
 * look: str name, u8 combat level, u8 skulled, u8 hits, u8 max hits, u8 sprites, uv each sprite (as the family sends
 *   them), u8 hair, u8 top, u8 trousers, u8 skin colour
 * </pre>
 *
 * <p>The client state is encoded by the family's generator into a buffer of its own, never the player's outbox: the
 * client is sent nothing for it. The sleep screen goes without its word's image.
 */
public final class ViewSeed {

    public static final int FORMAT = 3;

    /**
     * The packets the page's client state reads, by the custom client's opcode: logout, quests, duel items, trade
     * accept, trade confirm, duel rules, experience, bank, privacy, inventory, friend list, death, woken, private
     * message sent, small box, inventory slot, trade window, trade items, shop, ignores, tutorial, fatigue, black hole,
     * party, sleep, private message, inventory slot removed, trade closed, combat style, message, shop closed, kills,
     * friend, bank preset, equipment stats, stats, stat, trade's other accept, duel confirm, duel window, no logout, wrong
     * sleep word, bank closed, prayers, duel accept, big box, duel closed, ignore renamed, game settings, sleep fatigue,
     * option menu, bank slot, option menu closed, duel's other accept, equipment, equipment slot.
     */
    static final int[] STATE = {4, 5, 6, 15, 20, 30, 33, 42, 51, 53, 71, 83, 84, 87, 89, 90, 92, 97, 101, 109, 111, 114,
        115, 116, 117, 120, 123, 128, 129, 131, 137, 147, 149, 150, 153, 156, 159, 162, 172, 176, 183, 194, 203, 206, 210,
        222, 225, 237, 240, 244, 245, 249, 252, 253, 254, 255};

    private static final byte[] NONE = new byte[0];

    private byte[] b = new byte[1024];
    private int n;

    private ViewSeed() {}

    /** {@code p}'s seed, its view as it stands and its client's {@code state}. */
    public static byte[] of(GameWorld world, Player p, List<Outbound> state) {
        ViewSeed s = new ViewSeed();
        s.write(world, p);
        s.state(world, p, state);
        return Arrays.copyOf(s.b, s.n);
    }

    /** The state opcodes the family is sent, and the state's packets as its outbox frames them. */
    private void state(GameWorld world, Player p, List<Outbound> state) {
        ClientProfile.Family f = p.profile.family();
        Generator g = Codecs.generator(f, world);
        int[] view = Codecs.streamLayout(f).opcodes();
        int[] wires = new int[STATE.length];
        int count = 0;
        boolean[] taken = new boolean[256];
        for (int op : view) {
            taken[op] = op != 255;
        }
        for (int i = 0; i < STATE.length; i++) {
            int wire = g.opcode(new Outbound.Built(STATE[i], NONE));
            wires[i] = wire;
            if (wire < 0) {
                continue;
            }
            if (taken[wire]) {
                throw new IllegalStateException(f + " sends two packets as " + wire + ", the state's " + STATE[i] + " one of them");
            }
            taken[wire] = true;
            count++;
        }
        uv(count);
        for (int i = 0; i < STATE.length; i++) {
            if (wires[i] >= 0) {
                u8(wires[i]).u8(STATE[i]);
            }
        }
        Outbox o = new Outbox();
        o.plain(Codecs.framing(f), g);
        for (Outbound r : state) {
            o.send(r);
        }
        byte[] packets = o.take();
        uv(packets.length);
        room(packets.length);
        System.arraycopy(packets, 0, b, n, packets.length);
        n += packets.length;
    }

    private void write(GameWorld world, Player p) {
        ClientProfile profile = p.profile;
        Codecs.StreamLayout l = Codecs.streamLayout(profile.family());
        boolean notes = profile.family() == ClientProfile.Family.CUSTOM && world.config.bank().wantBankNotes();
        u8(FORMAT).uv(profile.version()).u8(profile.family().ordinal()).u8(world.config.client().viewDistance()).u8(notes ? 1 : 0);
        u8(l.framing()).u8(l.view());
        for (int op : l.opcodes()) {
            u8(op);
        }
        u8(l.ownXBits()).u8(l.npcIndexBits()).u8(l.npcIdBits()).u8(l.playerChat()).u8(l.npcChat());

        uv(Math.max(p.index, 0)).uv(p.x).uv(p.y).u8(p.sprite);
        look(world, p, p);

        PlayerView v = p.view;
        LocalPlayers players = v.players;
        int count = 0;
        for (int i = 0; i < players.size(); i++) {
            count += players.get(i) != null ? 1 : 0;
        }
        uv(count);
        for (int i = 0; i < players.size(); i++) {
            Player o = players.get(i);
            if (o == null) {
                continue;
            }
            boolean known = players.knownAt(i) != LocalPlayers.UNKNOWN;
            uv(players.indexAt(i)).zz(o.x - p.x).zz(o.y - p.y).u8(o.sprite).u8(known ? 1 : 0);
            if (known) {
                look(world, p, o);
            }
        }

        LocalNpcs npcs = v.npcs;
        count = 0;
        for (int i = 0; i < npcs.size(); i++) {
            count += npcs.get(i) != null ? 1 : 0;
        }
        uv(count);
        for (int i = 0; i < npcs.size(); i++) {
            Npc o = npcs.get(i);
            if (o != null) {
                uv(profile.npcIndex(npcs.indexAt(i))).zz(o.x - p.x).zz(o.y - p.y).u8(o.sprite).uv(o.id);
            }
        }

        LocalSet<GroundItem> items = v.items;
        count = 0;
        for (int i = 0; i < items.size(); i++) {
            GroundItem g = items.get(i);
            count += g != null && within(l.maxItem(), g.id) ? 1 : 0;
        }
        uv(count);
        for (int i = 0; i < items.size(); i++) {
            GroundItem g = items.get(i);
            if (g != null && within(l.maxItem(), g.id)) {
                zz(g.x - p.x).zz(g.y - p.y).uv(g.id).u8(g.noted ? 1 : 0);
            }
        }
        objects(p, v.objects, l.maxScenery(), true);
        objects(p, v.walls, l.maxBoundary(), false);
    }

    private static boolean within(int max, int id) {
        return max < 0 || id <= max;
    }

    private void objects(Player p, LocalSet<WorldObject> set, int max, boolean scenery) {
        int count = 0;
        for (int i = 0; i < set.size(); i++) {
            WorldObject w = set.get(i);
            count += w != null && within(max, shown(p, w, scenery)) ? 1 : 0;
        }
        uv(count);
        for (int i = 0; i < set.size(); i++) {
            WorldObject w = set.get(i);
            if (w != null && within(max, shown(p, w, scenery))) {
                zz(w.x() - p.x).zz(w.y() - p.y).uv(shown(p, w, scenery)).u8(w.direction());
            }
        }
    }

    /** The id the client was sent the object by. */
    private static int shown(Player p, WorldObject w, boolean scenery) {
        return scenery ? ViewUpdater.retroRock(p, w) : w.id();
    }

    /** {@code a}'s look as {@code viewer}'s client is sent it. */
    private void look(GameWorld world, Player viewer, Player a) {
        int combat;
        try {
            combat = ViewUpdater.combatLevel(world, a);
        } catch (UnsupportedOperationException e) {
            combat = 0;
        }
        str(a.username).u8(combat).u8(a.skulled() ? 1 : 0).u8(a.level[3]).u8(a.maxLevel[3]);
        ClientProfile.Family f = viewer.profile.family();
        if (a.possessing != null) {
            u8(0);
        } else {
            u8(a.wornItems.length);
            for (int w : a.wornItems) {
                uv(f == ClientProfile.Family.CUSTOM ? viewer.profile.worn(w) & 0xFFFF
                        : f == ClientProfile.Family.R38 ? fastrsc.server.protocol.rev38.ViewGenerator.retroAppearance(w)
                        : viewer.profile.worn(w) & 0xFF);
            }
        }
        // The colours and sprites as the client was sent them, a deliberate deviation (design §2, U260).
        u8(ClientProfile.hairColour(a.shownHairColour())).u8(ClientProfile.clothingColour(a.shownTopColour()))
                .u8(ClientProfile.clothingColour(a.shownTrouserColour())).u8(a.shownSkinColour(viewer.profile));
    }

    private ViewSeed u8(int v) {
        room(1);
        b[n++] = (byte) v;
        return this;
    }

    private ViewSeed uv(long v) {
        room(10);
        while ((v & ~0x7FL) != 0) {
            b[n++] = (byte) ((v & 0x7F) | 0x80);
            v >>>= 7;
        }
        b[n++] = (byte) v;
        return this;
    }

    private ViewSeed zz(int v) {
        long l = v;
        return uv((l << 1) ^ (l >> 63));
    }

    private ViewSeed str(String s) {
        byte[] u = s.getBytes(StandardCharsets.UTF_8);
        uv(u.length);
        room(u.length);
        System.arraycopy(u, 0, b, n, u.length);
        n += u.length;
        return this;
    }

    private void room(int k) {
        if (n + k > b.length) {
            b = Arrays.copyOf(b, Math.max(b.length * 2, n + k));
        }
    }
}
