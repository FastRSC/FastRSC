package fastrsc.tools.realmbake;

import fastrsc.server.GameServer;
import fastrsc.server.player.PlayerEvents;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import java.io.IOException;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeSet;
import java.util.function.Function;
import openrsc.gamedata.ServerConf;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.ServerRules;
import openrsc.gamedata.WorldProfile;
import openrsc.gamedata.defs.BoundaryLocs;
import openrsc.gamedata.defs.MiningDef;
import openrsc.gamedata.defs.NpcDef;
import openrsc.gamedata.defs.NpcLocs;
import openrsc.gamedata.defs.ObjectDef;
import openrsc.gamedata.defs.SceneryLocs;
import openrsc.gamedata.defs.WoodcuttingDef;
import openrsc.gamedata.landscape.LandscapeSource;

/**
 * What bot-lang-rs's script ruler (bot-lang-rs/ruler) puts in its worlds for a realm: the realm's rules it plays by,
 * its NPCs' facts, where its NPCs, scenery and boundaries stand, the doors any player opens, and what the trees and
 * rocks give. A tab-separated row a line, its kind first:
 *
 * <ul>
 *   <li>{@code version}: the file's {@link #VERSION}, its first row, which a reader of another refuses;
 *   <li>{@code rules}: game tick (ms), fatigue (1 kept), batching, {@code npc_blocking} mode, equipment tab,
 *       respawn x, y, the ticks from the warning to move to the logout of a player who does not, and whether a fight's
 *       ticks count towards it (the world's movement timer, {@link PlayerEvents#idleTimer}), and whether a banker's
 *       {@code Bank} command opens the bank ({@code right_click_bank}, Bankers.java:163);
 *   <li>{@code npc}: id, attackable, aggressive, combat level, hits, strength, respawn (s), for every NPC def;
 *   <li>{@code spawn}: an NPC's id and start x, y, in load order;
 *   <li>{@code scenery}: id, x, y, direction, its def's width and height; {@code wall}: id, x, y, direction; each
 *       as the world keeps it, one scenery a tile and one boundary a tile's side;
 *   <li>{@code door}: a boundary id any player opens with a click; {@code gate}: such a scenery id, width, height;
 *   <li>{@code gather}: a scenery id, the skill (8 Woodcut, 14 Mining), level, item, the percent chance a take
 *       empties it, its respawn (s).
 * </ul>
 *
 * <p>{@code RulerWorld <data root> <realm conf> <out file>}.
 */
public final class RulerWorld {

    /** The rows' shape: a change to any row's fields changes it, and the engine's {@code PLACEMENT_VERSION}. */
    static final int VERSION = 3;

    private static final int WOODCUT = 8;
    private static final int MINING = 14;

    private RulerWorld() {}

    public static void main(String[] args) throws Exception {
        if (args.length != 3) {
            throw new IllegalArgumentException("RulerWorld <data root> <realm conf> <out file>");
        }
        Path out = Path.of(args[2]);
        Files.createDirectories(out.toAbsolutePath().getParent());
        write(Path.of(args[0]), args[1], out);
    }

    /** The world of {@code conf}, a realm's conf on the data root {@code root}, written to {@code out}. */
    static void write(Path root, String conf, Path out) throws IOException {
        ServerConf server = ServerConf.at(root.resolve("conf/server"));
        WorldProfile world = WorldProfile.fromConfFile(root.resolve(conf));
        ServerData data;
        try (LandscapeSource landscape = world.openLandscape(server)) {
            data = ServerData.load(server, world, landscape);
        }
        ServerConfig.Game game = ConfigParser.parse(GameServer.confs(root, conf, Map.of()), root, conf).game();
        PlayerEvents.IdleTimer idle = PlayerEvents.idleTimer(game.gameTick(), game.idleTimer());
        try (Writer w = Files.newBufferedWriter(out, StandardCharsets.UTF_8)) {
            write(data, idle, conf, w);
        }
    }

    static void write(ServerData data, PlayerEvents.IdleTimer idle, String conf, Writer w) throws IOException {
        ServerRules r = data.world().rules();
        w.write("# ruler world of " + conf + "\n");
        row(w, "version", VERSION);
        row(w, "rules", r.gameTickMs(), bit(r.fatigue()), bit(r.batching()), r.npcBlocking().ordinal(),
                bit(r.equipmentTab()), data.world().respawn().x(), data.world().respawn().y(), idle.timeOutTicks(),
                bit(idle.countsFights()), bit(r.quickBank()));
        for (int id = 0; id < data.npcDefs().size(); id++) {
            NpcDef d = data.npcDefs().get(id);
            if (d != null) {
                row(w, "npc", id, bit(d.attackable()), bit(d.aggressive()), d.combatLevel(), d.hits(), d.strength(),
                        d.respawnTime());
            }
        }
        for (NpcLocs.Spawn s : data.npcLocs()) {
            row(w, "spawn", s.id(), s.start().x(), s.start().z());
        }
        TreeSet<Integer> sceneryIds = new TreeSet<>();
        for (SceneryLocs.Loc s : registered(data.sceneryLocs(), l -> List.of(l.pos().x(), l.pos().y()))) {
            ObjectDef d = data.object(s.id());
            int width = d == null ? 1 : d.width();
            int height = d == null ? 1 : d.height();
            row(w, "scenery", s.id(), s.pos().x(), s.pos().y(), s.direction(), width, height);
            sceneryIds.add(s.id());
        }
        TreeSet<Integer> boundaryIds = new TreeSet<>();
        for (BoundaryLocs.Loc b : registered(data.boundaryLocs(), l -> List.of(l.pos().x(), l.pos().y(), l.direction()))) {
            row(w, "wall", b.id(), b.pos().x(), b.pos().y(), b.direction());
            boundaryIds.add(b.id());
        }
        for (int id : boundaryIds) {
            if (data.isGenericFreeDoor(id)) {
                row(w, "door", id);
            }
        }
        for (int id : sceneryIds) {
            ObjectDef d = data.object(id);
            if (d != null && data.isGenericFreeSceneryDoor(id)) {
                row(w, "gate", id, d.width(), d.height());
            }
            WoodcuttingDef wood = data.woodcutting(id);
            if (wood != null) {
                row(w, "gather", id, WOODCUT, wood.requiredLevel(), wood.logId(), wood.fell(), wood.respawnTime());
            }
            MiningDef ore = data.mining(id);
            if (ore != null && ore.oreId() >= 0) {
                int empties = r.extendedMiningRocks() ? ore.depletion() : 100;
                row(w, "gather", id, MINING, ore.requiredLevel(), ore.oreId(), empties, ore.respawnTime());
            }
        }
    }

    /**
     * The locations the world keeps of {@code locs}, in their order: a later one at the same {@code place} (a scenery's
     * tile, a boundary's tile and side) takes the earlier's, as the world registers them ({@code Population.register}).
     */
    static <L> List<L> registered(List<L> locs, Function<L, List<Integer>> place) {
        Map<List<Integer>, Integer> last = new HashMap<>();
        for (int i = 0; i < locs.size(); i++) {
            last.put(place.apply(locs.get(i)), i);
        }
        List<L> out = new ArrayList<>();
        for (int i = 0; i < locs.size(); i++) {
            if (last.get(place.apply(locs.get(i))) == i) {
                out.add(locs.get(i));
            }
        }
        return out;
    }

    private static int bit(boolean b) {
        return b ? 1 : 0;
    }

    private static void row(Writer w, String kind, int... values) throws IOException {
        StringBuilder s = new StringBuilder(kind);
        for (int v : values) {
            s.append('\t').append(v);
        }
        w.write(s.append('\n').toString());
    }
}
