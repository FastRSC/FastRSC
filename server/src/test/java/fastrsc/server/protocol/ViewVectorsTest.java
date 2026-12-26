package fastrsc.server.protocol;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.server.TestWorld;
import fastrsc.server.event.GameEvent;
import fastrsc.server.login.SkillTable;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.NpcAppearance;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.CharacterStore;
import fastrsc.server.player.Mutes;
import fastrsc.server.protocol.ClientProfile.Family;
import fastrsc.server.view.ViewUpdater;
import fastrsc.world.spawn.NpcLoc;
import java.io.IOException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.IdentityHashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.params.ParameterizedTest;
import org.junit.jupiter.params.provider.EnumSource;

/**
 * The vectors the Rust view generators are held to ({@code rust/server/tests/protocol_view.rs}): a file a family,
 * {@code view-<family>.tsv}, written by the family's {@link ViewGenerator} of {@link Codecs#viewGenerator} into one
 * outbox, and held to its frozen copy ({@link ProtocolVectors#check}). Needs {@code -Dfastrsc.dataRoot}.
 *
 * <p>A file is a script, a line a step, its fields tab-separated, replayed from the top:
 *
 * <ul>
 * <li>{@code # ...}: a comment.
 * <li>{@code family <FAMILY>} and {@code frame <version>}: the family, and the client version the outbox is framed for,
 * as {@link ReferenceGenerator#outbox} frames it with ISAAC keys of four zeros (69's frames are 38's, a u16 length).
 * <li>{@code world <name> <notes>}: from here on a new generator, of a world whose {@code want_bank_notes} is
 * {@code notes}, and a new outbox. {@code name} is for the reader: {@code plain}, {@code notes} (bank notes and
 * {@code want_custom_rank_display}), {@code divided} ({@code divided_good_evil}, where a combat level throws).
 * <li>{@code epoch <n>}: the world's {@code viewEpoch} from here on.
 * <li>{@code player <handle> key=value...}: the state of the player the calls name {@code handle} ({@code p0},
 * {@code p1}, ...), as the generator reads it from here on. A line gives only the keys whose values differ from the
 * player line before it in the file, whatever that one's handle; the first gives every key. The keys:
 * {@code index}; {@code name} (quoted as {@link ProtocolVectors#quote}); {@code hash}; {@code appearanceId};
 * {@code version}, {@code skinLimit} and {@code maxPacket} (the profile is {@code ClientProfile.of(version,
 * limits of maxSkinColor skinLimit, false)}, whose {@code maxPacketLength} is {@code maxPacket});
 * {@code admin} ({@code isAdmin()}); {@code staff} ({@code hasElevatedPrivileges()}); {@code known} (the known player
 * pids); {@code bubble}; {@code damage}; {@code hp} ({@code hpUpdate}); {@code levels}; {@code maxLevels};
 * {@code chatTo} (the line's recipient: {@code -} for none, {@code P<index>} a player, {@code N<index>} an NPC),
 * {@code chatMuted} and {@code chat} (the message quoted, {@code null} for no line); {@code x}; {@code y};
 * {@code npcLook} (impersonating an NPC); {@code possessing}; {@code worn}; {@code hair}, {@code top} and
 * {@code trousers} (the shown colours); {@code skin} ({@code shownSkinColour(limit)}: one value where it is the same
 * for every limit, else a list by limit from 0 to 63); {@code skulled}; {@code invisible} and {@code invulnerable}
 * ({@code cacheBool} of each, false by default); {@code pkMode} ({@code cacheInt("pk_mode", 0)}); {@code group};
 * {@code icon} ({@code ViewUpdater.icon}); {@code iconAuthentic}; {@code combat} ({@code ViewUpdater.combatLevel}, or
 * {@code !} and the class it throws); {@code clan} (the clan tag quoted, or {@code null}); {@code muted}
 * ({@code Mutes.isMuted}); {@code shot} (the projectile: {@code -} for none, else the victim as {@code chatTo} names
 * a mob, a colon and the type).
 * <li>{@code npc <handle> key=value...}: an NPC ({@code n0}, {@code n1}, ...), likewise against the NPC line before
 * it: {@code index}; {@code damage}; {@code hits}; {@code maxHits}; {@code chatTo}; {@code chatMuted}; {@code chat};
 * {@code shot}.
 * <li>{@code call <method> <arguments>}: a call of the generator's method on the outbox, its arguments in the
 * method's order without the outbox: numbers and booleans as Java prints them, a player or an NPC by its handle, a
 * list in brackets, comma-separated. {@code mobsCleared}'s list is the first {@code count} indices.
 * {@code playerUpdates} is given the viewer, then the bubbles, chats, damages, projectiles, appearances, first
 * appearances and hp updates; {@code npcUpdates} the viewer, then the chats, the damaged and the projectiles.
 * <li>{@code !<class>}: the call on the line before threw an exception of this class. A {@code world} line follows.
 * <li>{@code returns <boolean>}: what the {@code boundaryRemoved} on the line before returned.
 * <li>{@code deferred [...]}: what the {@code playerUpdates} on the line before left in {@code deferred}, each by its
 * place in the call's appearances, from 0.
 * <li>{@code take <hex>}: what {@code outbox.take()} gives here, {@code -} for nothing.
 * </ul>
 *
 * <p>Within a call no two players share an index: the Rust generators tell a player from another by it.
 */
class ViewVectorsTest {

    /** {@code shownSkinColour}'s limits a player line covers: 0 to one less. */
    private static final int SKIN_LIMITS = 64;

    private static final int[] OFFSETS = {0, 1, -1, 15, -15, 16, -16, 17, -17, 31, -31, 32, -32, 63, -63, 64, -64, 127, -128, 128, 255, 256, -129};
    private static final int[] SPRITES = {0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 15, 16, -1, 255};
    private static final int[] PLAYER_INDICES = {0, 1, 1023, 1024, 2047, 2048, 16383, 65535, -1};
    private static final int[] NPC_INDICES = {0, 1, 999, 1000, 1499, 1500, 2499, 2500, 4095, 4096, 4999, 5000, 16383, 65535, -1};
    /** The NPC indices an update names: about each family's {@code npcIndexModulo}, none below 0. */
    private static final int[] NPC_UPDATE_INDICES = {0, 1, 999, 1000, 1499, 1500, 2499, 2500, 4095, 4096, 4999, 5000, 16383, 65535, 5001, 9999};
    private static final int[] NPC_IDS = {0, 1, 255, 256, 1023, 1024, 65535, -1};
    private static final int[] ENTITY_IDS = {0, 1, 46, 47, 73, 74, 112, 113, 179, 180, 194, 195, 213, 214, 255, 256, 260, 261, 306, 307, 381, 382,
        1188, 1189, 1289, 1290, 32767, 32768, 33074, 33075, 59999, 60000, 65535, 65536, -1};
    private static final int[] TILES = {0, 1, -1, 127, -128, 128, 255, 256, -129};
    private static final int[] DIRECTIONS = {0, 1, 2, 3, 4, 5, 6, 7, 8, 255, -1};
    private static final int[] CLEARS = {0, 1, -1, 127, -128, 255, 256, 32767, -32768, 65535, 65536};
    private static final int[] ICONS = {-1, 5, 0x0102, 2, -1, 0x01020304, 0, 1};
    /** {damage, hits, maximum hits}. */
    private static final int[][] HITS = {{0, 0, 0}, {1, 9, 10}, {-1, 255, 255}, {255, 256, 300}, {256, 0, 65535}, {Mob.NO_DAMAGE, 3, 3}};
    /** The tutorial island's bounds are 190 to 240 by 720 to 770: outside, inside, then its corners and a tile past each side. */
    private static final int[][] SPOTS = {{120, 648}, {200, 740}, {190, 720}, {240, 770}, {189, 740}, {241, 740}, {200, 719}, {200, 771}};
    private static final int[][] WORN = {
        {1, 2, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0},
        {1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12},
        {255, 256, 300, 225, 102, 227, 19, 83, 47, 12, 80, 144},
        {4, 5, 6, 225, 0, 0, 0, 0, 0, 0, 0, 0},
        {4, 5, 6, 102, 0, 0, 0, 0, 0, 0, 0, 0},
        {1, 2, 3, 0, 50, 0, 0, 0, 0, 0, 0, 0},
        {1, 2, 3, 0, 50, 20, 0, 0, 60, 30, 70, 0},
        {0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0},
        {181, 226, 26, 27, 36, 45, 54, 86, 87, 104, 115, 122},
        {-1, 145, 200, 1000, 65535, 0, 0, 0, 0, 0, 0, 0},
    };
    private static final String[] SAFE = {"Hello there", "Selling lobsters 200gp each!", "ok"};
    private static final String[] MESSAGES = {
        "",
        "a",
        "Hello there",
        "@red@Colours ~ and symbols: !?.,;:'\"-+=_()[]{}<>#%&*/\\|^`$",
        "UPPER lower 0123456789",
        "@que@already a quest line",
        "(Muted) said so itself",
        "h\u00e9llo \u20ac \u00a3",
        "\ud83d\ude00 smile",
        words(80),
        words(255),
        words(256),
        words(300),
    };

    private static final Map<Player, String> CLANS = new IdentityHashMap<>();
    private static GameWorld plain;
    private static GameWorld notes;
    private static GameWorld divided;
    private static SkillTable skills;

    @BeforeAll
    static void worlds() throws IOException {
        plain = world(Map.of("want_bank_notes", "false", "want_custom_rank_display", "false", "divided_good_evil", "false"));
        notes = world(Map.of("want_bank_notes", "true", "want_custom_rank_display", "true", "divided_good_evil", "false"));
        divided = world(Map.of("want_bank_notes", "false", "want_custom_rank_display", "false", "divided_good_evil", "true"));
        skills = SkillTable.of(plain.config);
    }

    private static GameWorld world(Map<String, String> overrides) throws IOException {
        GameWorld w = TestWorld.of("uranium.conf", overrides);
        w.clanTag = CLANS::get;
        return w;
    }

    @ParameterizedTest
    @EnumSource(Family.class)
    void view(Family family) throws IOException {
        String text;
        // The worlds and the clan tags are every family's.
        synchronized (ViewVectorsTest.class) {
            CLANS.clear();
            text = new Script(family).run();
        }
        ProtocolVectors.check("view-" + family.name() + ".tsv", text);
    }

    /** {@code n} characters of plain words. */
    private static String words(int n) {
        StringBuilder b = new StringBuilder();
        while (b.length() < n) {
            b.append("The quick brown fox jumps over the lazy dog. ");
        }
        return b.substring(0, n);
    }

    private static int pick(int[] of, int k) {
        return of[Math.floorMod(k, of.length)];
    }

    /** The versions of a family's clients, the first the one its outbox is framed for. */
    private static int[] versions(Family f) {
        return switch (f) {
            case CUSTOM -> new int[] {10010, 10009, 10001, 19999};
            case R38 -> new int[] {38, 39, 40};
            case R198 -> new int[] {198, 197};
            case R201 -> new int[] {201, 200};
            case R235 -> new int[] {235, 233, 234};
            default -> new int[] {Integer.parseInt(f.name().substring(1))};
        };
    }

    private static GameEvent skull() {
        return new GameEvent(null, "skull", GameEvent.Dedup.ALLOW_MULTIPLE, 1) {
            @Override
            protected void run() {}
        };
    }

    /** One family's script. */
    private static final class Script {

        private final StringBuilder out = new StringBuilder(1 << 18);
        private final Family family;
        private final boolean retro;
        private final boolean custom;
        private final int[] versions;
        private final int version;
        private final ClientProfile profile;
        private final Map<Mob, String> handles = new IdentityHashMap<>();
        /** Each mob's state as its last line gave it. */
        private final Map<Mob, String> described = new IdentityHashMap<>();
        private Map<String, String> lastPlayer = Map.of();
        private Map<String, String> lastNpc = Map.of();
        private int players;
        private int npcs;
        private GameWorld world;
        private String worldName;
        private ViewGenerator g;
        private Outbox o;

        Script(Family family) {
            this.family = family;
            this.retro = family == Family.R38;
            this.custom = family == Family.CUSTOM;
            this.versions = versions(family);
            this.version = versions[0];
            this.profile = ClientProfile.of(version, ClientProfile.LoginLimits.NONE, false);
        }

        String run() {
            out.append("# The ").append(family.name()).append(" view generator's calls and what its outbox takes after them (ViewVectorsTest.java).\n");
            out.append("# The outbox is framed for a client of version ").append(version).append(", its ISAAC keys 0 0 0 0.\n");
            out.append("family\t").append(family.name()).append('\n');
            out.append("frame\t").append(version).append('\n');
            world(plain, "plain");
            mobs();
            handlers(true);
            clears();
            npcUpdates();
            chats(true);
            events();
            appearances();
            overflow();
            world(notes, "notes");
            handlers(false);
            if (custom) {
                // Only the custom client is sent the world's icons.
                chats(false);
            }
            world(divided, "divided");
            faults();
            notThisView();
            return out.toString();
        }

        // ---- the script's lines ----

        private void world(GameWorld w, String name) {
            world = w;
            worldName = name;
            g = Codecs.viewGenerator(family, w);
            o = family == Family.R69 ? ReferenceGenerator.plainOutbox(version, Codecs.generator(family, w))
                    : ReferenceGenerator.outbox(version, new int[] {0, 0, 0, 0});
            out.append("world\t").append(name).append('\t').append(w.config.bank().wantBankNotes()).append('\n');
            epoch(0);
        }

        private void epoch(int e) {
            world.viewEpoch = e;
            out.append("epoch\t").append(e).append('\n');
        }

        private void nextEpoch() {
            epoch(world.viewEpoch + 1);
        }

        /** A call's line, then the call; whether it returned. After a throw the generator and the outbox are new. */
        private boolean call(String name, Runnable r, Object... args) {
            out.append("call\t").append(name);
            for (Object a : args) {
                out.append('\t').append(a);
            }
            out.append('\n');
            try {
                r.run();
                return true;
            } catch (RuntimeException e) {
                out.append('!').append(e.getClass().getName()).append('\n');
                world(world, worldName);
                return false;
            }
        }

        private void take() {
            out.append("take\t").append(ProtocolVectors.hex(o.take())).append('\n');
        }

        /** How a line names a mob by its index. */
        private static String ref(Mob m) {
            return m == null ? "-" : (m.isNpc() ? "N" : "P") + m.index();
        }

        private static String shot(Mob m) {
            return m.projectile == null ? "-" : ref(m.projectile.victim()) + ":" + m.projectile.type();
        }

        private static void chat(Map<String, String> d, Mob m) {
            Mob.ChatLine c = m.chat;
            d.put("chatTo", c == null ? "-" : ref(c.recipient()));
            d.put("chatMuted", String.valueOf(c != null && c.muted()));
            d.put("chat", c == null ? "null" : ProtocolVectors.quote(c.message()));
        }

        private Map<String, String> describe(Player p) {
            Map<String, String> d = new LinkedHashMap<>();
            d.put("index", String.valueOf(p.index));
            d.put("name", ProtocolVectors.quote(p.username));
            d.put("hash", String.valueOf(p.usernameHash));
            d.put("appearanceId", String.valueOf(p.appearanceId));
            d.put("version", String.valueOf(p.profile.version()));
            d.put("skinLimit", String.valueOf(p.profile.maxSkinColor()));
            d.put("maxPacket", String.valueOf(p.profile.maxPacketLength()));
            d.put("admin", String.valueOf(p.isAdmin()));
            d.put("staff", String.valueOf(p.hasElevatedPrivileges()));
            d.put("known", ProtocolVectors.text(p.knownPlayerPids == null ? new int[0] : Arrays.copyOf(p.knownPlayerPids, p.knownPlayersCount)));
            d.put("bubble", String.valueOf(p.actionBubble));
            d.put("damage", String.valueOf(p.damageUpdate));
            d.put("hp", String.valueOf(p.hpUpdate));
            d.put("levels", ProtocolVectors.text(p.level));
            d.put("maxLevels", ProtocolVectors.text(p.maxLevel));
            chat(d, p);
            d.put("x", String.valueOf(p.x));
            d.put("y", String.valueOf(p.y));
            d.put("npcLook", String.valueOf(p.impersonation.npc != null));
            d.put("possessing", String.valueOf(p.possessing != null));
            d.put("worn", ProtocolVectors.text(p.wornItems));
            d.put("hair", String.valueOf(p.shownHairColour()));
            d.put("top", String.valueOf(p.shownTopColour()));
            d.put("trousers", String.valueOf(p.shownTrouserColour()));
            int[] skin = new int[SKIN_LIMITS];
            boolean oneSkin = true;
            for (int limit = 0; limit < SKIN_LIMITS; limit++) {
                skin[limit] = p.shownSkinColour(limit);
                oneSkin &= skin[limit] == skin[0];
            }
            d.put("skin", oneSkin ? String.valueOf(skin[0]) : ProtocolVectors.text(skin));
            d.put("skulled", String.valueOf(p.skulled()));
            d.put("invisible", String.valueOf(p.cacheBool("invisible", false)));
            d.put("invulnerable", String.valueOf(p.cacheBool("invulnerable", false)));
            d.put("pkMode", String.valueOf(p.cacheInt("pk_mode", 0)));
            d.put("group", String.valueOf(p.groupId));
            d.put("icon", String.valueOf(ViewUpdater.icon(world, p)));
            d.put("iconAuthentic", String.valueOf(ViewUpdater.iconAuthentic(p)));
            String combat;
            try {
                combat = String.valueOf(ViewUpdater.combatLevel(world, p));
            } catch (RuntimeException e) {
                combat = "!" + e.getClass().getName();
            }
            d.put("combat", combat);
            String clan = world.clanTag.apply(p);
            d.put("clan", clan == null ? "null" : ProtocolVectors.quote(clan));
            d.put("muted", String.valueOf(Mutes.isMuted(world, p)));
            d.put("shot", shot(p));
            return d;
        }

        private Map<String, String> describe(Npc n) {
            Map<String, String> d = new LinkedHashMap<>();
            d.put("index", String.valueOf(n.index));
            d.put("damage", String.valueOf(n.damageUpdate));
            d.put("hits", String.valueOf(n.level[Npc.HITS]));
            d.put("maxHits", String.valueOf(n.maxLevel[Npc.HITS]));
            chat(d, n);
            d.put("shot", shot(n));
            return d;
        }

        /** The mob's handle, after a line of its state when that is not what its last line gave. */
        private String handle(Mob m) {
            boolean npc = m.isNpc();
            String h = handles.get(m);
            if (h == null) {
                h = npc ? "n" + npcs++ : "p" + players++;
                handles.put(m, h);
            }
            Map<String, String> now = npc ? describe((Npc) m) : describe((Player) m);
            String all = now.toString();
            if (!all.equals(described.get(m))) {
                described.put(m, all);
                Map<String, String> last = npc ? lastNpc : lastPlayer;
                out.append(npc ? "npc" : "player").append('\t').append(h);
                for (Map.Entry<String, String> e : now.entrySet()) {
                    if (!e.getValue().equals(last.get(e.getKey()))) {
                        out.append('\t').append(e.getKey()).append('=').append(e.getValue());
                    }
                }
                out.append('\n');
                if (npc) {
                    lastNpc = now;
                } else {
                    lastPlayer = now;
                }
            }
            return h;
        }

        private String handles(List<? extends Mob> mobs) {
            StringBuilder b = new StringBuilder("[");
            for (int i = 0; i < mobs.size(); i++) {
                if (i > 0) {
                    b.append(',');
                }
                b.append(handle(mobs.get(i)));
            }
            return b.append(']').toString();
        }

        // ---- the mobs the calls read ----

        private Player player(String name, int index) {
            return player(name, index, 0x0123_4567_89ab_cdL * (index + 1) + 37);
        }

        private Player player(String name, int index, long hash) {
            Player p = new Player(name, hash, skills.count(), 0);
            p.index = index;
            p.x = SPOTS[0][0];
            p.y = SPOTS[0][1];
            p.profile = profile;
            System.arraycopy(skills.minLevels(), 0, p.level, 0, p.level.length);
            System.arraycopy(skills.minLevels(), 0, p.maxLevel, 0, p.maxLevel.length);
            return p;
        }

        /** A player with a client of {@code version} that logged in with {@code skinLimit}, which only a custom client's profile keeps. */
        private Player viewer(String name, int index, int version, int skinLimit) {
            Player p = player(name, index);
            p.profile = ClientProfile.of(version, new ClientProfile.LoginLimits(0, 0, 0, 0, 0, skinLimit, false), false);
            return p;
        }

        private Npc npc(int index) {
            return new Npc(index, new NpcLoc(0, 100, 100, 100, 100, 100, 100), plain.image.definitions().npc(0), skills.minLevels());
        }

        // ---- the generator's methods ----

        private void appearanceKeepalive() {
            call("appearanceKeepalive", () -> g.appearanceKeepalive(o));
        }

        private void playersBegin(int x, int y, int sprite, int known) {
            call("playersBegin", () -> g.playersBegin(o, x, y, sprite, known), x, y, sprite, known);
        }

        private void retroPlayersBegin(int index, int x, int y, int sprite) {
            call("retroPlayersBegin", () -> g.retroPlayersBegin(o, index, x, y, sprite), index, x, y, sprite);
        }

        private void playerAdded(Player viewer, int index, int dx, int dy, int sprite) {
            String v = handle(viewer);
            call("playerAdded", () -> g.playerAdded(o, viewer, index, dx, dy, sprite), v, index, dx, dy, sprite);
        }

        private void npcsBegin(int known) {
            call("npcsBegin", () -> g.npcsBegin(o, known), known);
        }

        private void npcAdded(int index, int dx, int dy, int sprite, int id) {
            call("npcAdded", () -> g.npcAdded(o, index, dx, dy, sprite, id), index, dx, dy, sprite, id);
        }

        private void kept() {
            call("kept", () -> g.kept(o));
        }

        private void moved(int sprite) {
            call("moved", () -> g.moved(o, sprite), sprite);
        }

        private void turned(int sprite) {
            call("turned", () -> g.turned(o, sprite), sprite);
        }

        private void removed() {
            call("removed", () -> g.removed(o));
        }

        private void mobsEnd() {
            call("mobsEnd", () -> g.mobsEnd(o));
        }

        /** {@code indices} is longer than {@code count}, as the engine's is. */
        private void mobsCleared(boolean npcs, int[] indices, int count) {
            call("mobsCleared", () -> g.mobsCleared(o, npcs, indices, count), npcs, ProtocolVectors.text(Arrays.copyOf(indices, count)));
        }

        /** The call, what it deferred and what the outbox takes. */
        private ViewGenerator.PlayerUpdates playerUpdates(Player viewer, ViewGenerator.PlayerUpdates u) {
            String v = handle(viewer);
            String bubbles = handles(u.bubbles);
            String chats = handles(u.chats);
            String damages = handles(u.damages);
            String projectiles = handles(u.projectiles);
            String appearances = handles(u.appearances);
            String first = handles(u.firstAppearances);
            String hp = handles(u.hpUpdates);
            if (call("playerUpdates", () -> g.playerUpdates(o, viewer, u), v, bubbles, chats, damages, projectiles, appearances, first, hp)) {
                int[] deferred = new int[u.deferred.size()];
                for (int i = 0; i < deferred.length; i++) {
                    deferred[i] = place(u.appearances, u.deferred.get(i));
                }
                out.append("deferred\t").append(ProtocolVectors.text(deferred)).append('\n');
            }
            take();
            return u;
        }

        private static int place(List<Player> in, Player p) {
            for (int i = 0; i < in.size(); i++) {
                if (in.get(i) == p) {
                    return i;
                }
            }
            throw new IllegalStateException("a player deferred that was not among the appearances");
        }

        private void npcUpdates(Player viewer, List<Npc> chats, List<Npc> damaged, List<Npc> projectiles) {
            String v = handle(viewer);
            String c = handles(chats);
            String d = handles(damaged);
            String p = handles(projectiles);
            call("npcUpdates", () -> g.npcUpdates(o, viewer, chats, List.of(), damaged, projectiles), v, c, d, p);
            take();
        }

        private void sceneryBegin() {
            call("sceneryBegin", () -> g.sceneryBegin(o));
        }

        private void sceneryAdded(int id, int dx, int dy, int direction) {
            call("sceneryAdded", () -> g.sceneryAdded(o, id, dx, dy, direction), id, dx, dy, direction);
        }

        private void sceneryRemoved(int dx, int dy, int direction) {
            call("sceneryRemoved", () -> g.sceneryRemoved(o, dx, dy, direction), dx, dy, direction);
        }

        private void boundariesBegin() {
            call("boundariesBegin", () -> g.boundariesBegin(o));
        }

        private void boundaryAdded(int id, int dx, int dy, int direction) {
            call("boundaryAdded", () -> g.boundaryAdded(o, id, dx, dy, direction), id, dx, dy, direction);
        }

        private void boundaryRemoved(int dx, int dy, int direction) {
            boolean[] told = new boolean[1];
            if (call("boundaryRemoved", () -> told[0] = g.boundaryRemoved(o, dx, dy, direction), dx, dy, direction)) {
                out.append("returns\t").append(told[0]).append('\n');
            }
        }

        private void itemsBegin() {
            call("itemsBegin", () -> g.itemsBegin(o));
        }

        private void itemAdded(int id, int dx, int dy, boolean noted) {
            call("itemAdded", () -> g.itemAdded(o, id, dx, dy, noted), id, dx, dy, noted);
        }

        private void itemRemoved(int id, int dx, int dy, boolean noted) {
            call("itemRemoved", () -> g.itemRemoved(o, id, dx, dy, noted), id, dx, dy, noted);
        }

        private void itemOutOfRange(int id, int dx, int dy, boolean noted) {
            call("itemOutOfRange", () -> g.itemOutOfRange(o, id, dx, dy, noted), id, dx, dy, noted);
        }

        private void handlerEnd(boolean changed) {
            call("handlerEnd", () -> g.handlerEnd(o, changed), changed);
        }

        private void clearsBegin() {
            call("clearsBegin", () -> g.clearsBegin(o));
        }

        private void clear(int dx, int dy) {
            call("clear", () -> g.clear(o, dx, dy), dx, dy);
        }

        private void clearsEnd() {
            call("clearsEnd", () -> g.clearsEnd(o));
        }

        // ---- the positions ----

        private void mobs() {
            out.append("# the players' and the NPCs' positions\n");
            Player knows = player("knows", 3);
            knows.knownPlayerPids = new int[] {1, 2047, 65535, 0, 1024};
            knows.knownPlayersCount = 3;
            Player fresh = player("fresh", 4);
            Random r = new Random(1000 + family.ordinal());
            int k = 0;
            int[][] begins = retro
                    ? new int[][] {{0, 0, 0, 0}, {1, 120, 648, 7}, {2047, 65535, 65535, 15}, {65535, 65536, -1, 16}, {-1, -1, 944, 255}}
                    : new int[][] {{0, 0, 0, 0}, {2047, 8191, 7, 255}, {2048, 8192, 8, 256}, {-1, -1, -1, -1}, {120, 648, 9, 3}};
            for (int b = 0; b < begins.length; b++) {
                int[] at = begins[b];
                if (retro) {
                    retroPlayersBegin(at[0], at[1], at[2], at[3]);
                } else {
                    playersBegin(at[0], at[1], at[2], at[3]);
                    known(b % 2 == 1, k);
                }
                // The first packet has no player in it.
                for (int i = 0; i < 27 && b > 0; i++, k++) {
                    playerAdded(k % 2 == 0 ? knows : fresh, pick(PLAYER_INDICES, k), pick(OFFSETS, k), pick(OFFSETS, k * 7 + 3), pick(SPRITES, k));
                }
                mobsEnd();
                take();
            }
            int[] knowns = {0, 1, 255, 256, -1};
            for (int b = 0; b < knowns.length; b++) {
                npcsBegin(knowns[b]);
                if (!retro) {
                    known(b == 2, k);
                }
                for (int i = 0; i < 27 && b > 0; i++, k++) {
                    npcAdded(pick(NPC_INDICES, k), pick(OFFSETS, k), pick(OFFSETS, k * 7 + 3), pick(SPRITES, k), pick(NPC_IDS, k * 3 + 1));
                }
                mobsEnd();
                take();
            }
            for (int round = 0; round < 4; round++) {
                boolean npcsRound = round % 2 == 1;
                int known = r.nextInt(40);
                if (npcsRound) {
                    npcsBegin(known);
                } else if (retro) {
                    retroPlayersBegin(r.nextInt(2048), r.nextInt(1 << 16), r.nextInt(1 << 16), r.nextInt(10));
                } else {
                    playersBegin(r.nextInt(2048), r.nextInt(8192), r.nextInt(10), known);
                }
                for (int i = 0; i < known && !retro; i++) {
                    switch (r.nextInt(4)) {
                        case 0 -> kept();
                        case 1 -> moved(r.nextInt(8));
                        case 2 -> turned(r.nextInt(10));
                        default -> removed();
                    }
                }
                for (int i = r.nextInt(30); i > 0; i--) {
                    int dx = r.nextInt(31) - 15;
                    int dy = r.nextInt(31) - 15;
                    int sprite = r.nextInt(10);
                    if (npcsRound) {
                        npcAdded(r.nextInt(5000), dx, dy, sprite, r.nextInt(794));
                    } else {
                        playerAdded(r.nextBoolean() ? knows : fresh, r.nextInt(2048), dx, dy, sprite);
                    }
                }
                mobsEnd();
                take();
            }
            if (retro) {
                int[] indices = new int[320];
                for (int i = 0; i < indices.length; i++) {
                    // An unregistered mob's index is -1.
                    indices[i] = i % 11 == 3 ? -1 : i * 7919 & 0xFFFF;
                }
                indices[1] = 65535;
                indices[2] = 65536;
                for (int count : new int[] {0, 1, 3, 300}) {
                    mobsCleared(false, indices, count);
                    take();
                    mobsCleared(true, indices, count);
                    take();
                }
            }
        }

        /** The known mobs' entries: every sprite of each kind, or one of each. */
        private void known(boolean every, int k) {
            if (every) {
                for (int s : SPRITES) {
                    kept();
                    moved(s);
                    turned(s);
                    removed();
                }
            } else {
                kept();
                moved(pick(SPRITES, k));
                turned(pick(SPRITES, k + 5));
                removed();
            }
        }

        // ---- scenery, boundaries, ground items, clears ----

        private void handlers(boolean first) {
            out.append("# scenery, boundaries and ground items\n");
            sceneryBegin();
            for (int i = 0; i < ENTITY_IDS.length; i++) {
                sceneryAdded(ENTITY_IDS[i], pick(TILES, i), pick(TILES, i * 5 + 2), pick(DIRECTIONS, i));
                if (i % 4 == 0) {
                    sceneryRemoved(pick(TILES, i + 3), pick(TILES, i * 2 + 1), pick(DIRECTIONS, i + 1));
                }
            }
            handlerEnd(true);
            take();
            sceneryBegin();
            sceneryAdded(1, 2, 3, 4);
            sceneryRemoved(5, 6, 7);
            handlerEnd(false);
            take();
            sceneryBegin();
            handlerEnd(true);
            take();
            sceneryBegin();
            handlerEnd(false);
            take();

            boundariesBegin();
            for (int i = 0; i < ENTITY_IDS.length; i++) {
                boundaryAdded(ENTITY_IDS[i], pick(TILES, i + 1), pick(TILES, i * 5 + 4), pick(DIRECTIONS, i + 2));
                if (i % 4 == 0) {
                    boundaryRemoved(pick(TILES, i + 5), pick(TILES, i * 2), pick(DIRECTIONS, i + 3));
                }
            }
            handlerEnd(true);
            take();
            boundariesBegin();
            boundaryAdded(1, 2, 3, 0);
            boundaryRemoved(5, 6, 1);
            handlerEnd(false);
            take();
            boundariesBegin();
            boundaryRemoved(-1, 127, 3);
            handlerEnd(true);
            take();

            itemsBegin();
            for (int i = 0; i < ENTITY_IDS.length; i++) {
                boolean noted = i % 2 == 0;
                itemAdded(ENTITY_IDS[i], pick(TILES, i), pick(TILES, i * 5 + 2), noted);
                itemRemoved(ENTITY_IDS[i], pick(TILES, i * 5 + 2), pick(TILES, i), !noted);
                itemOutOfRange(ENTITY_IDS[i], pick(TILES, i + 4), pick(TILES, i + 4), noted);
            }
            handlerEnd(true);
            take();
            itemsBegin();
            itemAdded(1, 2, 3, true);
            itemRemoved(1, 2, 3, false);
            itemOutOfRange(1, 2, 3, true);
            handlerEnd(false);
            take();
            itemsBegin();
            handlerEnd(true);
            take();
            // Payloads about the length an authentic frame's length takes two bytes from.
            for (int[] n : new int[][] {{38, 2}, {39, 1}, {39, 0}, {40, 0}}) {
                itemsBegin();
                for (int i = 0; i < n[0]; i++) {
                    itemAdded(1 + i, i, -i, i % 3 == 0);
                }
                for (int i = 0; i < n[1]; i++) {
                    itemOutOfRange(2, i, 5 - i, false);
                }
                handlerEnd(true);
                take();
            }
            // Three handlers in one take.
            sceneryBegin();
            sceneryAdded(5, -3, 4, 2);
            handlerEnd(true);
            boundariesBegin();
            boundaryAdded(2, 1, 1, 1);
            handlerEnd(true);
            itemsBegin();
            itemRemoved(10, 0, 0, true);
            handlerEnd(true);
            take();
            if (first) {
                Random r = new Random(2000 + family.ordinal());
                sceneryBegin();
                for (int i = 0; i < 200; i++) {
                    if (i % 3 == 2) {
                        sceneryRemoved(r.nextInt(256) - 128, r.nextInt(256) - 128, r.nextInt(8));
                    } else {
                        sceneryAdded(r.nextInt(1300), r.nextInt(256) - 128, r.nextInt(256) - 128, r.nextInt(8));
                    }
                }
                handlerEnd(true);
                take();
            }
        }

        private void clears() {
            out.append("# location clears and the appearance screen's keepalive\n");
            clearsBegin();
            clearsEnd();
            take();
            clearsBegin();
            for (int i = 0; i < CLEARS.length; i++) {
                clear(CLEARS[i], pick(CLEARS, i * 3 + 1));
            }
            clearsEnd();
            take();
            appearanceKeepalive();
            take();
        }

        // ---- the NPCs' updates ----

        private void npcUpdates() {
            out.append("# the NPCs' updates\n");
            nextEpoch();
            Player[] viewers = new Player[versions.length];
            for (int i = 0; i < viewers.length; i++) {
                viewers[i] = viewer("npcwatcher" + i, 2100 + i, versions[i], 0);
            }
            Player watcher = viewers[0];
            Player near = player("near", 5);
            Player far = player("far", 65535);
            Npc other = npc(7);
            Mob[] recipients = {null, near, other, far};
            List<Npc> none = List.of();
            npcUpdates(watcher, none, none, none);

            for (int i = 0; i < MESSAGES.length; i++) {
                Npc n = npc(NPC_UPDATE_INDICES[i]);
                n.chat = Mob.ChatLine.said(MESSAGES[i], recipients[i % recipients.length]);
                npcUpdates(watcher, List.of(n), none, none);
            }

            nextEpoch();
            List<Npc> damaged = new ArrayList<>();
            for (int i = 0; i < HITS.length; i++) {
                Npc n = npc(NPC_UPDATE_INDICES[i * 2 + 1]);
                n.damageUpdate = HITS[i][0];
                n.level[Npc.HITS] = HITS[i][1];
                n.maxLevel[Npc.HITS] = HITS[i][2];
                damaged.add(n);
            }
            npcUpdates(watcher, none, damaged, none);

            Npc archer = npc(40);
            archer.projectile = new Mob.Projectile(near, 1);
            Npc mage = npc(4095);
            mage.projectile = new Mob.Projectile(other, 2);
            Npc odd = npc(5001);
            odd.projectile = new Mob.Projectile(far, -1);
            List<Npc> shots = List.of(archer, mage, odd);
            npcUpdates(watcher, none, none, shots);

            List<Npc> chats = new ArrayList<>();
            int[] talkers = {50, 1001, 5000, 65535};
            for (int i = 0; i < talkers.length; i++) {
                Npc n = npc(talkers[i]);
                n.chat = Mob.ChatLine.said(SAFE[i % SAFE.length], recipients[i]);
                chats.add(n);
            }
            // The first viewer's lines are every later viewer's while the epoch stands.
            for (Player v : viewers) {
                npcUpdates(v, chats, damaged, shots);
            }

            // A line is encoded once an epoch.
            Npc talker = npc(60);
            talker.chat = Mob.ChatLine.said("first", near);
            nextEpoch();
            npcUpdates(watcher, List.of(talker), none, none);
            talker.chat = Mob.ChatLine.said("second", null);
            npcUpdates(watcher, List.of(talker), none, none);
            nextEpoch();
            npcUpdates(watcher, List.of(talker), none, none);

            nextEpoch();
            List<Npc> crowd = new ArrayList<>();
            for (int i = 0; i < 120; i++) {
                Npc n = npc(100 + i);
                n.chat = Mob.ChatLine.said(SAFE[i % SAFE.length], recipients[i % recipients.length]);
                n.damageUpdate = i;
                n.level[Npc.HITS] = 120 - i;
                n.maxLevel[Npc.HITS] = 120;
                crowd.add(n);
            }
            npcUpdates(watcher, crowd, crowd, none);
        }

        // ---- the players' updates ----

        /** Chat lines by who says them, where, to whom and muted or not, for each kind of viewer. */
        private void chats(boolean first) {
            out.append("# the players' chat\n");
            nextEpoch();
            Player normal = viewer("normal", 2000, version, 4);
            Player admin = viewer("admin", 2001, version, 4);
            admin.groupId = 1;
            Player owner = viewer("owner", 2002, version, 4);
            owner.groupId = 0;
            Player mod = viewer("mod", 2003, version, 4);
            mod.groupId = 3;
            Player playerMod = viewer("playermod", 2004, version, 4);
            playerMod.groupId = 8;
            Player listener = player("listener", 5);
            Npc npc = npc(7);
            Mob[] recipients = {null, listener, npc};
            List<Player> speakers = new ArrayList<>();
            int k = 0;
            for (int group : new int[] {10, 0, 3, 8, 5}) {
                for (int spot = 0; spot < 3; spot++) {
                    for (int muted = 0; muted < 2; muted++) {
                        for (Mob to : recipients) {
                            Player s = player("s" + k, 100 + k);
                            s.groupId = group;
                            int[] at = spot < 2 ? SPOTS[spot] : SPOTS[2 + k % 6];
                            s.x = at[0];
                            s.y = at[1];
                            s.preferredIcon = pick(ICONS, k);
                            if (k % 5 == 0) {
                                s.flags = new CharacterStore.UserFlags(-1L, null, null, false);
                            }
                            s.chat = Mob.ChatLine.typed(SAFE[k % SAFE.length], to, muted == 1);
                            speakers.add(s);
                            k++;
                        }
                    }
                }
            }
            for (int group : new int[] {1, 2, 4, 6, 7, 9, 11, -1}) {
                for (int spot = 0; spot < 2; spot++) {
                    Player s = player("s" + k, 100 + k);
                    s.groupId = group;
                    s.x = SPOTS[spot][0];
                    s.y = SPOTS[spot][1];
                    s.preferredIcon = pick(ICONS, k);
                    s.chat = Mob.ChatLine.typed(SAFE[k % SAFE.length], null, false);
                    speakers.add(s);
                    k++;
                }
            }
            for (Player v : first ? new Player[] {normal, admin, owner, mod, playerMod} : new Player[] {normal, admin}) {
                ViewGenerator.PlayerUpdates u = new ViewGenerator.PlayerUpdates();
                u.chats.addAll(speakers);
                playerUpdates(v, u);
            }
            if (!first) {
                return;
            }
            // Each line alone, so that one a chat code refuses costs no other.
            for (int i = 0; i < MESSAGES.length; i++) {
                Player s = player("m" + i, 400 + i);
                s.chat = Mob.ChatLine.typed(MESSAGES[i], i % 3 == 1 ? listener : null, false);
                ViewGenerator.PlayerUpdates u = new ViewGenerator.PlayerUpdates();
                u.chats.add(s);
                playerUpdates(normal, u);
                Player q = player("q" + i, 450 + i);
                q.chat = Mob.ChatLine.typed(MESSAGES[i], recipients[i % recipients.length], true);
                ViewGenerator.PlayerUpdates muted = new ViewGenerator.PlayerUpdates();
                muted.chats.add(q);
                playerUpdates(mod, muted);
                playerUpdates(admin, muted);
            }
        }

        /** Bubbles, hits, projectiles and party hits. */
        private void events() {
            out.append("# the players' bubbles, hits, projectiles and party hits\n");
            nextEpoch();
            Player watcher = viewer("watcher", 2010, version, 4);

            ViewGenerator.PlayerUpdates bubbles = new ViewGenerator.PlayerUpdates();
            int[] items = {-1, 0, 1, 255, 256, 65535, 0x0B0B};
            for (int i = 0; i < items.length; i++) {
                Player b = player("b" + i, 600 + i);
                b.actionBubble = items[i];
                bubbles.bubbles.add(b);
            }
            playerUpdates(watcher, bubbles);

            ViewGenerator.PlayerUpdates damages = new ViewGenerator.PlayerUpdates();
            for (int i = 0; i < HITS.length; i++) {
                Player d = player("d" + i, i == 0 ? 0 : i == 1 ? 65535 : 620 + i);
                d.damageUpdate = HITS[i][0];
                d.level[SkillTable.HITS] = HITS[i][1];
                d.maxLevel[SkillTable.HITS] = HITS[i][2];
                damages.damages.add(d);
            }
            playerUpdates(watcher, damages);

            Player target = player("target", 640);
            Player farTarget = player("fartarget", 65534);
            Npc beast = npc(4095);
            Player c1 = player("c1", 641);
            c1.projectile = new Mob.Projectile(target, 1);
            Player c2 = player("c2", 642);
            c2.projectile = new Mob.Projectile(beast, 2);
            Player c3 = player("c3", 643);
            c3.projectile = new Mob.Projectile(farTarget, -1);
            Player c4 = player("c4", 2047);
            c4.projectile = new Mob.Projectile(beast, 65535);
            Npc shooter = npc(12);
            shooter.projectile = new Mob.Projectile(target, 0);
            Npc farShooter = npc(5000);
            farShooter.projectile = new Mob.Projectile(beast, 3);
            ViewGenerator.PlayerUpdates projectiles = new ViewGenerator.PlayerUpdates();
            projectiles.projectiles.addAll(List.of(c1, c2, c3, c4, shooter, farShooter));
            playerUpdates(watcher, projectiles);

            // Party hits alone, which the engine sends no packet for, and no update at all.
            ViewGenerator.PlayerUpdates party = new ViewGenerator.PlayerUpdates();
            int[] servers = {-1, 0, 5, 65535};
            for (int i = 0; i < servers.length; i++) {
                Player h = player("h" + i, 660 + i);
                h.hpUpdate = servers[i];
                h.level[SkillTable.HITS] = HITS[i + 1][1];
                h.maxLevel[SkillTable.HITS] = HITS[i + 1][2];
                party.hpUpdates.add(h);
            }
            playerUpdates(watcher, party);
            playerUpdates(watcher, new ViewGenerator.PlayerUpdates());

            // Every kind in one packet.
            Player speaker = player("speaker", 670);
            speaker.chat = Mob.ChatLine.typed("Selling lobsters", null, false);
            Player one = player("appone", 671);
            Player two = player("apptwo", 672);
            ViewGenerator.PlayerUpdates all = new ViewGenerator.PlayerUpdates();
            all.bubbles.addAll(bubbles.bubbles);
            all.chats.add(speaker);
            all.damages.addAll(damages.damages);
            all.projectiles.addAll(projectiles.projectiles);
            all.appearances.addAll(List.of(one, two, speaker));
            all.firstAppearances.addAll(List.of(two, speaker));
            all.hpUpdates.addAll(party.hpUpdates);
            playerUpdates(watcher, all);
        }

        private int lookCount;

        private Player look() {
            int k = lookCount++;
            Player p = player("look" + k, 700 + k);
            System.arraycopy(WORN[0], 0, p.wornItems, 0, Player.WORN_SLOTS);
            return p;
        }

        /** Players of every look an appearance has. */
        private List<Player> looks() {
            List<Player> all = new ArrayList<>();
            for (int[] worn : WORN) {
                for (int state = 0; state < 4; state++) {
                    Player p = look();
                    System.arraycopy(worn, 0, p.wornItems, 0, Player.WORN_SLOTS);
                    if ((state & 1) != 0) {
                        p.cache.put("invisible", true);
                    }
                    if ((state & 2) != 0) {
                        p.cache.put("invulnerable", true);
                    }
                    all.add(p);
                }
            }
            Player possessor = look();
            System.arraycopy(WORN[1], 0, possessor.wornItems, 0, Player.WORN_SLOTS);
            possessor.possessing = npc(9);
            all.add(possessor);
            Player hidden = look();
            hidden.possessing = player("possessed", 9);
            hidden.cache.put("invisible", true);
            hidden.cache.put("invulnerable", true);
            all.add(hidden);
            // Cache values of other types read as the defaults.
            Player typed = look();
            typed.cache.put("invisible", "true");
            typed.cache.put("invulnerable", 1);
            all.add(typed);
            for (Object mode : new Object[] {1, 255, 300, -1, 5L, "2", true}) {
                Player p = look();
                p.cache.put("pk_mode", mode);
                all.add(p);
            }
            Player skulled = look();
            skulled.skullEvent = skull();
            all.add(skulled);
            for (int[] c : new int[][] {{0, 0, 0, 0}, {9, 14, 14, 4}, {255, 255, 255, 255}, {256, 300, -1, 42}}) {
                Player p = look();
                p.hairColour = c[0];
                p.topColour = c[1];
                p.trouserColour = c[2];
                p.skinColour = c[3];
                all.add(p);
            }
            for (int[] c : new int[][] {{0xffc030, 0xff0000, 0x0080ff, 0xECDED0}, {1, 2, 3, 4}, {0x123456, 0x654321, 0xabcdef, 0x0066FF},
                {0xffffff, 0xffffff, 0, 0x86668e}, {0x303030, 0x303030, 0x303030, 0x608080}}) {
                Player p = look();
                p.impersonation.npc = new NpcAppearance(c[0], c[1], c[2], c[3]);
                all.add(p);
            }
            for (int group = 0; group <= 11; group++) {
                Player p = look();
                p.groupId = group;
                p.preferredIcon = pick(ICONS, group);
                all.add(p);
            }
            for (String tag : new String[] {"TAG", "", "h\u00e9 \u20ac", words(80)}) {
                Player p = look();
                CLANS.put(p, tag);
                all.add(p);
            }
            String[] names = {"a", "twelve chars", "MiXed Case 9", "h\u00e9ro", ""};
            long[] hashes = {0, -1, Long.MIN_VALUE, Long.MAX_VALUE, 1};
            for (int i = 0; i < names.length; i++) {
                Player p = player(names[i], 900 + i, hashes[i]);
                System.arraycopy(WORN[1], 0, p.wornItems, 0, Player.WORN_SLOTS);
                all.add(p);
            }
            for (int index : new int[] {0, 1, 2047, 2048, 16383, 65535}) {
                all.add(player("i" + index, index));
            }
            int[][] maxima = {{99, 99, 99, 99, 99, 99, 99}, {1, 1, 1, 10, 99, 1, 1}, {255, 255, 255, 255, 255, 255, 255}, {0, 0, 0, 0, 0, 0, 0},
                {40, 1, 60, 45, 70, 43, 59}, {99, 99, 99, 99, 1, 99, 99}};
            for (int[] m : maxima) {
                Player p = look();
                System.arraycopy(m, 0, p.maxLevel, 0, m.length);
                all.add(p);
            }
            return all;
        }

        private void appearances() {
            out.append("# the players' appearances\n");
            nextEpoch();
            List<Player> looks = looks();
            Player a = viewer("looker", 2020, version, 0);
            Player b = viewer("lookerb", 2021, versions[1 % versions.length], 4);
            b.appearanceId = 65535;
            b.groupId = 1;
            Player c = viewer("lookerc", 2022, versions[2 % versions.length], 19);
            c.appearanceId = 65536 + 7;
            Player d = viewer("lookerd", 2023, versions[3 % versions.length], 42);
            d.appearanceId = 1;
            Player e = viewer("lookere", 2024, version, 63);
            e.appearanceId = 300;
            // The first viewer's encoding is the second's while the epoch stands.
            playerUpdates(a, shown(looks, true));
            playerUpdates(b, shown(looks, false));
            nextEpoch();
            playerUpdates(c, shown(looks, false));
            playerUpdates(d, shown(looks, true));
            nextEpoch();
            playerUpdates(e, shown(looks, false));

            // A look that changes within an epoch is sent as it was encoded, and as it is in the next.
            Player changing = look();
            Player own = viewer("own", 2025, version, 4);
            own.appearanceId = 12;
            nextEpoch();
            playerUpdates(own, shown(List.of(changing, own), true));
            changing.hairColour = 7;
            changing.wornItems[0] = 99;
            changing.skullEvent = skull();
            own.wornItems[4] = 50;
            playerUpdates(own, shown(List.of(changing, own), false));
            playerUpdates(a, shown(List.of(changing, own), false));
            nextEpoch();
            playerUpdates(own, shown(List.of(changing, own), false));
        }

        private static ViewGenerator.PlayerUpdates shown(List<Player> appearances, boolean first) {
            ViewGenerator.PlayerUpdates u = new ViewGenerator.PlayerUpdates();
            u.appearances.addAll(appearances);
            if (first) {
                u.firstAppearances.addAll(appearances);
            }
            return u;
        }

        /** More than the client's buffer holds: what is deferred, what is sent all the same, and where a packet ends for the next. */
        private void overflow() {
            out.append("# more updates than the client's buffer holds\n");
            nextEpoch();
            Player viewer = viewer("crowded", 2030, version, 4);
            // A custom client's buffer is six times an authentic one's: its appearances are made long by a clan tag.
            int n = custom ? 112 : 220;
            String tag = custom ? words(230) : null;
            List<Player> crowd = new ArrayList<>();
            for (int i = 0; i < n; i++) {
                Player p = player("c" + i, 3000 + i);
                System.arraycopy(WORN[1], 0, p.wornItems, 0, Player.WORN_SLOTS);
                if (tag != null) {
                    CLANS.put(p, tag);
                }
                crowd.add(p);
            }
            if (!custom) {
                ViewGenerator.PlayerUpdates u = playerUpdates(viewer, shown(crowd, true));
                assertTrue(!u.deferred.isEmpty() && u.deferred.size() < n, family + ": " + u.deferred.size() + " of " + n + " appearances deferred");
            }

            // The viewer's own and a new player's that speaks or shows a bubble are sent past the buffer, in a further packet.
            Player speaker = crowd.get(n - 2);
            speaker.chat = Mob.ChatLine.typed("Hello there", null, false);
            Player bubbler = crowd.get(n - 3);
            bubbler.actionBubble = 7;
            ViewGenerator.PlayerUpdates pinned = new ViewGenerator.PlayerUpdates();
            pinned.appearances.addAll(crowd);
            pinned.appearances.add(viewer);
            pinned.firstAppearances.addAll(List.of(bubbler, speaker, crowd.get(n - 1)));
            pinned.chats.add(speaker);
            pinned.bubbles.add(bubbler);
            playerUpdates(viewer, pinned);
            assertTrue(!pinned.deferred.isEmpty() && pinned.deferred.size() < n, family + ": " + pinned.deferred.size() + " of " + n + " appearances deferred");
            if (custom) {
                return;
            }

            // The other updates alone past the buffer: they go in as many packets as they take, and of the appearances only
            // the viewer's own and a new bubble's.
            Player[] bubblers = new Player[4];
            for (int i = 0; i < bubblers.length; i++) {
                bubblers[i] = player("bb" + i, 3500 + i);
                bubblers[i].actionBubble = 10 + i;
            }
            ViewGenerator.PlayerUpdates events = new ViewGenerator.PlayerUpdates();
            for (int i = 0; i < 1100; i++) {
                events.bubbles.add(bubblers[i % bubblers.length]);
            }
            events.appearances.addAll(List.of(crowd.get(0), viewer, bubblers[1], crowd.get(1), bubblers[2]));
            events.firstAppearances.addAll(List.of(bubblers[1], crowd.get(1)));
            playerUpdates(viewer, events);
        }

        /** A world of divided good and evil, where a combat level throws. */
        private void faults() {
            out.append("# an appearance whose combat level throws\n");
            nextEpoch();
            Player viewer = viewer("dividedviewer", 2040, version, 4);
            Player seen = player("seen", 2041);
            playerUpdates(viewer, shown(List.of(seen), true));
            Player bubbler = player("dividedbubble", 2042);
            bubbler.actionBubble = 3;
            ViewGenerator.PlayerUpdates u = new ViewGenerator.PlayerUpdates();
            u.bubbles.add(bubbler);
            playerUpdates(viewer, u);
        }

        /** The methods of the other kind of view, retro or not, which throw. */
        private void notThisView() {
            out.append("# the methods of the other kind of view\n");
            if (retro) {
                playersBegin(1, 2, 3, 4);
                kept();
                moved(1);
                turned(1);
                removed();
            } else {
                retroPlayersBegin(1, 2, 3, 4);
                mobsCleared(false, new int[] {1, 2, 3}, 2);
                mobsCleared(true, new int[] {1, 2, 3}, 0);
            }
            appearanceKeepalive();
            take();
        }
    }
}
