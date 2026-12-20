package openrsc.nav.engine;

import static org.junit.jupiter.api.Assertions.assertTrue;

import java.util.Arrays;
import openrsc.bot.api.eligibility.AccountFacts;
import openrsc.gamedata.ServerData;
import openrsc.gamedata.data.NpcId;
import openrsc.gamedata.defs.NpcDef;
import openrsc.gamedata.world.CollisionMap;
import openrsc.nav.RealDefs;
import org.junit.jupiter.api.Test;

class DangerMapWildernessTest {

    @Test
    void anAggressorInTheWildernessExposesAnyLevelThereAndKeepsTheCeilingAtLeastItsThreshold() {
        ServerData env = RealDefs.serverData();
        CollisionMap map = env.collisionMap();
        DangerMap danger = DangerMap.build(env.npcSpawns(), env::npc, map);
        int wildSpawns = 0;
        for (ServerData.NpcSpawn s : env.npcSpawns()) {
            NpcDef def = env.npc(s.id());
            if (def == null
                    || !def.attackable()
                    || !def.aggressive()
                    || AccountFacts.wildernessLevel(s.startX(), s.startZ()) == 0
                    || map.componentId(s.startX(), s.startZ()) == 0) {
                continue;
            }
            int c = ClusterGeometry.clusterOf(s.startX(), s.startZ());
            int idx = index(c, s.startX(), s.startZ());
            String at = def.name() + " at (" + s.startX() + ", " + s.startZ() + ")";
            assertTrue(danger.exposureAt(c, idx) == DangerMap.ANY_LEVEL, at);
            assertTrue(danger.ceilingAt(c, idx) >= def.combatLevel() * 2 + 1, at);
            wildSpawns++;
        }
        assertTrue(wildSpawns > 10, wildSpawns + " aggressors spawn in the wilderness");
        int marked = 0;
        for (int c = 0; c < danger.clusterCount(); c++) {
            short[] ceil = danger.ceilCells(c);
            for (int i = 0; ceil != null && i < ceil.length; i++) {
                assertTrue(ceil[i] == 0 || Arrays.binarySearch(danger.ladder, ceil[i]) >= 0, c + ": " + i);
            }
            short[] exposure = danger.exposureCells(c);
            for (int i = 0; exposure != null && i < exposure.length; i++) {
                int x = ClusterGeometry.minX(c) + i % ClusterGeometry.CLUSTER_SIZE;
                int z = ClusterGeometry.minY(c) + i / ClusterGeometry.CLUSTER_SIZE;
                int e = exposure[i] & 0xFFFF;
                if (e == DangerMap.ANY_LEVEL) {
                    assertTrue(AccountFacts.wildernessLevel(x, z) > 0, x + ", " + z);
                    marked++;
                } else {
                    assertTrue(e == 0 || Arrays.binarySearch(danger.ladder, e) >= 0, x + ", " + z);
                }
            }
        }
        assertTrue(marked > wildSpawns, marked + " tiles marked");
    }

    /**
     * A black knight picks a target up to its box grown by four tiles, farther than one step.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/npc/NpcBehavior.java#L387-L388">NpcBehavior.canAggro</a>
     */
    @Test
    void anAggressorOfAWideRadiusIsChargedOutToTheBoundsItPicksTargetsIn() {
        ServerData env = RealDefs.serverData();
        DangerMap danger = DangerMap.build(env.npcSpawns(), env::npc, env.collisionMap());
        int far = 0;
        for (ServerData.NpcSpawn s : env.npcSpawns()) {
            if (s.id() != NpcId.BLACK_KNIGHT.id()) {
                continue;
            }
            for (int z = s.minZ() - 6; z <= s.maxZ() + 6; z++) {
                for (int x = s.minX() - 6; x <= s.maxX() + 6; x++) {
                    int out = Math.max(Math.max(s.minX() - x, x - s.maxX()), Math.max(s.minZ() - z, z - s.maxZ()));
                    int c = ClusterGeometry.clusterOf(x, z);
                    if (out <= 1 || c < 0 || c >= danger.clusterCount() || danger.rawBaseAt(c, index(c, x, z)) == 0) {
                        continue;
                    }
                    assertTrue(out <= DangerMap.AGGRO_BOUNDS || nearAnother(env, s, x, z), x + ", " + z);
                    far++;
                }
            }
        }
        assertTrue(far > 0, "no tile charged past a black knight's box and one step");
    }

    /**
     * Every tile of an aggressor's box grown by four is exposed below its threshold, charged or not:
     * another player may have drawn it there, and it picks a target anywhere inside those bounds. A
     * ghost reaches one step, so most of those tiles are not charged.
     *
     * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/npc/NpcBehavior.java#L387-L388">NpcBehavior.canAggro</a>
     */
    @Test
    void anAggressorExposesItsWholeBoxGrownByItsBounds() {
        ServerData env = RealDefs.serverData();
        DangerMap danger = DangerMap.build(env.npcSpawns(), env::npc, env.collisionMap());
        int uncharged = 0;
        for (ServerData.NpcSpawn s : env.npcSpawns()) {
            NpcDef def = env.npc(s.id());
            if (s.id() != NpcId.GHOST.id() || def == null || !def.aggressive()) {
                continue;
            }
            int threshold = def.combatLevel() * 2 + 1;
            for (int z = s.minZ() - DangerMap.AGGRO_BOUNDS; z <= s.maxZ() + DangerMap.AGGRO_BOUNDS; z++) {
                for (int x = s.minX() - DangerMap.AGGRO_BOUNDS; x <= s.maxX() + DangerMap.AGGRO_BOUNDS; x++) {
                    int c = ClusterGeometry.clusterOf(x, z);
                    int i = index(c, x, z);
                    assertTrue(danger.exposesAt(c, i, threshold - 1), x + ", " + z);
                    assertTrue(danger.exposesIn(c, threshold - 1), x + ", " + z);
                    if (danger.rawBaseAt(c, i) == 0) {
                        uncharged++;
                    }
                }
            }
        }
        assertTrue(uncharged > 0, "every exposed tile is charged too");
    }

    /** Whether an aggressor other than {@code s} has tile {@code (x, z)} within its own bounds. */
    private static boolean nearAnother(ServerData env, ServerData.NpcSpawn s, int x, int z) {
        return env.npcSpawns().stream()
                .filter(o ->
                        o != s && env.npc(o.id()) != null && env.npc(o.id()).aggressive())
                .anyMatch(o -> x >= o.minX() - DangerMap.AGGRO_BOUNDS
                        && x <= o.maxX() + DangerMap.AGGRO_BOUNDS
                        && z >= o.minZ() - DangerMap.AGGRO_BOUNDS
                        && z <= o.maxZ() + DangerMap.AGGRO_BOUNDS);
    }

    private static int index(int c, int x, int z) {
        return (z - ClusterGeometry.minY(c)) * ClusterGeometry.CLUSTER_SIZE + (x - ClusterGeometry.minX(c));
    }
}
