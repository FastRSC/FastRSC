package fastrsc.tools.realmbake;

import java.io.IOException;
import java.io.Writer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.TreeSet;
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
 *   <li>{@code rules}: game tick (ms), fatigue (1 kept), batching, {@code npc_blocking} mode, equipment tab,
 *       respawn x, y;
 *   <li>{@code npc}: id, attackable, aggressive, combat level, hits, strength, respawn (s), for every NPC def;
 *   <li>{@code spawn}: an NPC's id and start x, y, in load order;
 *   <li>{@code scenery}: id, x, y, direction, its def's width and height; {@code wall}: id, x, y, direction;
 *   <li>{@code door}: a boundary id any player opens with a click; {@code gate}: such a scenery id, width, height;
 *   <li>{@code gather}: a scenery id, the skill (8 Woodcut, 14 Mining), level, item, the percent chance a take
 *       empties it, its respawn (s).
 * </ul>
 *
 * <p>{@code RulerWorld <data root> <realm conf> <out file>}.
 */
public final class RulerWorld {

    private static final int WOODCUT = 8;
    private static final int MINING = 14;

    private RulerWorld() {}

    public static void main(String[] args) throws Exception {
        if (args.length != 3) {
            throw new IllegalArgumentException("RulerWorld <data root> <realm conf> <out file>");
        }
        Path root = Path.of(args[0]);
        ServerConf conf = ServerConf.at(root.resolve("conf/server"));
        WorldProfile world = WorldProfile.fromConfFile(root.resolve(args[1]));
        ServerData data;
        try (LandscapeSource landscape = world.openLandscape(conf)) {
            data = ServerData.load(conf, world, landscape);
        }
        Path out = Path.of(args[2]);
        Files.createDirectories(out.toAbsolutePath().getParent());
        try (Writer w = Files.newBufferedWriter(out, StandardCharsets.UTF_8)) {
            write(data, args[1], w);
        }
    }

    static void write(ServerData data, String conf, Writer w) throws IOException {
        ServerRules r = data.world().rules();
        w.write("# ruler world of " + conf + "\n");
        row(w, "rules", r.gameTickMs(), bit(r.fatigue()), bit(r.batching()), r.npcBlocking().ordinal(),
                bit(r.equipmentTab()), data.world().respawn().x(), data.world().respawn().y());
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
        for (SceneryLocs.Loc s : data.sceneryLocs()) {
            ObjectDef d = data.object(s.id());
            int width = d == null ? 1 : d.width();
            int height = d == null ? 1 : d.height();
            row(w, "scenery", s.id(), s.pos().x(), s.pos().y(), s.direction(), width, height);
            sceneryIds.add(s.id());
        }
        TreeSet<Integer> boundaryIds = new TreeSet<>();
        for (BoundaryLocs.Loc b : data.boundaryLocs()) {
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
