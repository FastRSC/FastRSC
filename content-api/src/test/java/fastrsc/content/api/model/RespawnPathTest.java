package fastrsc.content.api.model;

import static org.junit.jupiter.api.Assertions.assertTrue;

import fastrsc.content.api.Server;
import fastrsc.content.api.ServerConfiguration;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.external.EntityHandler;
import fastrsc.content.api.model.world.World;
import fastrsc.server.Settings;
import fastrsc.server.action.Content;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Npc;
import fastrsc.server.rng.Streams;
import fastrsc.testing.TestInputs;
import fastrsc.world.WorldImage;
import fastrsc.world.config.ConfSettings;
import fastrsc.world.config.ConfigParser;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.spawn.NpcLoc;
import java.io.IOException;
import java.util.List;
import java.util.Map;
import org.junit.jupiter.api.Tag;
import org.junit.jupiter.api.Test;

/**
 * The only live A* walk of an NPC: a banker, or Gundai, asked for the bank outside a bank walks to its spawn by the
 * search 20 tiles deep (Bankers.java:73-76, Gundai.java:51-53, Mob.java:699-713). Such an NPC stands only in its box: its
 * roam picks a tile of the box (NpcBehavior.java:157-166) and the step off a player's tile keeps to the box
 * (Npc.java:920-944); a walk to its spawn cut short is asked again from a tile of its path. From every tile of the box
 * out of every bank, and from every tile of the path found from there, the path is at most {@code Npc.MAX_PATH}
 * waypoints, which the NPC's queue holds; upstream's could hold 51 (Path.java:201-205), as a path from the box widened by
 * 12 (WalkingQueue.java:96-101) can be, but no such NPC stands there. The NPC then walks the longest, one waypoint a
 * tick, to the tile before its spawn, which the search leaves out of the path (AStarPathfinder.java:118-133). On world
 * images of the data root's confs, with no server around them. Needs {@code -Dfastrsc.dataRoot}.
 */
class RespawnPathTest {

    private static final int[] WALKERS = {NpcId.BANKER.id(), NpcId.FAIRY_BANKER.id(), NpcId.BANKER_ALKHARID.id(),
        NpcId.GNOME_BANKER.id(), NpcId.JUNGLE_BANKER.id(), NpcId.GUNDAI.id()};
    private static final int FULL_BLOCK = 0x70;

    @Test
    void everyRespawnWalkOnUraniumFitsTheQueue() throws IOException {
        longest("uranium.conf");
    }

    @Test
    @Tag("cabbage")
    void everyRespawnWalkOnCabbageFitsTheQueue() throws IOException {
        longest("rsccabbage.conf");
    }

    private static void longest(String conf) throws IOException {
        java.nio.file.Path dataRoot = TestInputs.dataRoot();
        ConfSettings raw = ConfSettings.empty().read(dataRoot.resolve("connections.conf")).read(dataRoot.resolve(conf));
        ServerConfig config = ConfigParser.parse(raw, dataRoot, conf);
        Settings settings = Settings.read(raw, config.game().gameTick(), true);
        GameWorld engine = new GameWorld(config, WorldImage.build(dataRoot, config), Streams.seeded(1), 0, settings.durationTick());
        engine.populate();
        World world = world(engine, settings, dataRoot);
        int mapData = world.getServer().getConfig().BASED_MAP_DATA;
        int longest = 0;
        String where = "none";
        int walkers = 0;
        int widest = 0;
        Npc walker = null;
        Point from = null;
        // Paths overlap, so the same search comes up again and again; the world does not change between them.
        Map<List<Integer>, java.util.Optional<Path>> searched = new java.util.HashMap<>();
        for (int i = 0; i < engine.npcCount; i++) {
            Npc n = engine.npcs[i];
            if (n == null || !walker(n.id)) {
                continue;
            }
            walkers++;
            NpcLoc loc = n.loc;
            Point spawn = new Point(loc.startX(), loc.startY());
            for (int x = loc.minX() - 12; x <= loc.maxX() + 12; x++) {
                for (int y = loc.minY() - 12; y <= loc.maxY() + 12; y++) {
                    if ((engine.traversalMask(x, y) & FULL_BLOCK) != 0 || Point.location(x, y).isInBank(mapData)) {
                        continue;
                    }
                    boolean inBox = x >= loc.minX() && x <= loc.maxX() && y >= loc.minY() && y <= loc.maxY();
                    Path path = searched(searched, world, n, new Point(x, y), spawn);
                    if (path == null) {
                        continue;
                    }
                    widest = Math.max(widest, path.waypoints().size());
                    if (!inBox) {
                        continue;
                    }
                    if (path.waypoints().size() > longest) {
                        longest = path.waypoints().size();
                        where = "NPC " + n.id + " of spawn " + spawn + " from " + x + "," + y;
                        walker = n;
                        from = new Point(x, y);
                    }
                    for (Point w : path.waypoints()) {
                        Path again = w.isInBank(mapData) ? null : searched(searched, world, n, w, spawn);
                        if (again != null && again.waypoints().size() > longest) {
                            longest = again.waypoints().size();
                            where = "NPC " + n.id + " of spawn " + spawn + " from " + w + ", on the way from " + x + "," + y;
                            walker = n;
                            from = w;
                        }
                    }
                }
            }
        }
        System.out.println(conf + ": " + walkers + " NPCs, longest " + longest + " (" + where + "); from the box widened by 12, "
                + widest);
        assertTrue(walkers > 0, "bankers on " + conf);
        assertTrue(longest <= Npc.MAX_PATH, conf + ": " + longest + " waypoints, " + where);
        walks(engine, world, walker, from);
    }

    /**
     * The NPC put on {@code from} walks the search's path to its spawn: a waypoint a step, each the next tile, one a tick, as
     * {@code WalkingQueue.processNextMovement} takes them (WalkingQueue.java:66-110).
     */
    private static void walks(GameWorld engine, World world, Npc n, Point from) {
        n.x = from.getX();
        n.y = from.getY();
        engine.regions.moved(n);
        Path path = search(world, n, from, new Point(n.loc.startX(), n.loc.startY()));
        java.util.List<Point> waypoints = java.util.List.copyOf(path.waypoints());
        new WalkingQueue(world, n).setPath(path);
        // The other NPCs stand aside: one standing on the path stops the walk (U230), and the queue, not a crowd, is
        // what this walk measures.
        for (int i = 0; i < engine.npcCount; i++) {
            Npc other = engine.npcs[i];
            if (other != null && other != n && !other.removed) {
                engine.regions.remove(other);
            }
        }
        fastrsc.server.npc.Pathing pathing = new fastrsc.server.npc.Pathing(engine);
        java.util.List<Point> walked = new java.util.ArrayList<>();
        for (int step = 0; step < waypoints.size(); step++) {
            pathing.step(n);
            walked.add(new Point(n.x, n.y));
        }
        org.junit.jupiter.api.Assertions.assertEquals(waypoints, walked, "the tiles walked, from " + from);
        Point last = walked.getLast();
        assertTrue(Math.max(Math.abs(last.getX() - n.loc.startX()), Math.abs(last.getY() - n.loc.startY())) == 1,
                "beside the spawn, the search's end left out of its path: " + last);
    }

    private static Path searched(Map<List<Integer>, java.util.Optional<Path>> searched, World world, Npc n, Point from, Point to) {
        return searched.computeIfAbsent(List.of(n.index, from.getX(), from.getY()),
                k -> java.util.Optional.ofNullable(search(world, n, from, to))).orElse(null);
    }

    /** {@code walkToEntityAStar}'s search (Mob.java:703-713): its path, or null for none. */
    static Path search(World world, Npc n, Point from, Point to) {
        if (Math.abs(from.getX() - to.getX()) > 20 || Math.abs(from.getY() - to.getY()) > 20) {
            return null;
        }
        AStarPathfinder search = new AStarPathfinder(world, from, to, 20);
        search.feedPath(new Path(world.npc(n), Path.PathType.WALK_TO_ENTITY));
        return search.findPath();
    }

    private static boolean walker(int id) {
        for (int w : WALKERS) {
            if (w == id) {
                return true;
            }
        }
        return false;
    }

    /** The content API's world over {@code engine}, as {@code ContentModule} makes it, with only what this test reaches. */
    private static World world(GameWorld engine, Settings settings, java.nio.file.Path dataRoot) {
        fastrsc.content.api.constants.Skill.init(engine.skills.names());
        ServerConfiguration config = new ServerConfiguration(engine.config, settings);
        Server server = new Server(config, new EntityHandler(engine.image.definitions()),
                new fastrsc.content.api.event.rsc.handler.GameEventHandler(engine.events),
                new fastrsc.content.api.util.languages.I18NService(dataRoot),
                new fastrsc.content.api.constants.Constants(new fastrsc.content.api.constants.Skills(engine.skills)));
        Content.Engine handlers = new Content.Engine(engine, settings, null, null, null, null, i -> null, List::of, List.of(), Map.of(),
                dataRoot, null, null, null, null, null);
        return new World(server, handlers);
    }
}
