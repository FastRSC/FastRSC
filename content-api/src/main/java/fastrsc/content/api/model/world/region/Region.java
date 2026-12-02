package fastrsc.content.api.model.world.region;

import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;
import java.util.Collection;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.entity.Entity;
import fastrsc.content.api.model.entity.GameObject;

/**
 * Upstream's {@code Region} (com/openrsc/server/model/world/region/Region.java): a view of one of the
 * engine's regions, whose objects it holds in registration order, as upstream's {@code LinkedHashMultimap}
 * keeps a tile's (Region.java:39).
 */
public class Region {

    private final World world;
    private final int regionX;
    private final int regionY;

    Region(World world, int regionX, int regionY) {
        this.world = world;
        this.regionX = regionX;
        this.regionY = regionY;
    }

    /**
     * Region.java:102-104: every player in the region, in last-move order, as a live view of the engine's list
     * ({@code Regions}). Upstream's is the {@code LinkedHashMultimap}'s values, whose iterator takes the next entry as it
     * hands out the one before and checks nothing (Region.java:29): a player that moves while it is handed out is put
     * at the end and handed out again when the walk reaches it, as a group teleport does to each player it moves within
     * the region (Event.java:1327-1350). A move of the player taken as next, before it is reached, would have the
     * multimap walk on from where it stood; no walker does that, each moving only the player in hand.
     */
    public Collection<Player> getPlayers() {
        int region = index();
        fastrsc.server.model.Regions regions = world.engine().regions;
        return new java.util.AbstractCollection<>() {
            @Override
            public java.util.Iterator<Player> iterator() {
                return new java.util.Iterator<>() {
                    private fastrsc.server.model.player.Player next = regions.firstPlayer(region);
                    private int removals = next == null ? 0 : next.regionRemovals;

                    @Override
                    public boolean hasNext() {
                        if (next != null && next.regionRemovals != removals) {
                            throw new fastrsc.server.Unreachable("a walk of a region's players moves only the player in hand, never the"
                                    + " one taken as next (Region.java:29)");
                        }
                        return next != null;
                    }

                    @Override
                    public Player next() {
                        if (!hasNext()) {
                            throw new java.util.NoSuchElementException();
                        }
                        fastrsc.server.model.player.Player at = next;
                        next = at.regionNext;
                        removals = next == null ? 0 : next.regionRemovals;
                        return world.player(at);
                    }
                };
            }

            @Override
            public int size() {
                return regions.players(region).size();
            }
        };
    }

    /** The engine's index of this region. */
    private int index() {
        return fastrsc.world.map.WorldArea.region(regionX * fastrsc.world.map.WorldArea.REGION_SIZE,
                regionY * fastrsc.world.map.WorldArea.REGION_SIZE);
    }

    /** Region.java:173-175. */
    @Override
    public String toString() {
        return toString(true, true, true, true);
    }

    /**
     * Region.java:177-192: each kind's {@code LinkedHashMultimap} values, which iterate in the order their entries
     * were put (Region.java:29-44): the players and NPCs in last-move order, the ground items and objects in the order
     * they were registered, as the engine's regions keep them.
     */
    public String toString(boolean debugPlayers, boolean debugNpcs, boolean debugItems, boolean debugObjects) {
        fastrsc.server.model.Regions regions = world.engine().regions;
        StringBuilder sb = new StringBuilder(2000);
        if (debugPlayers) {
            java.util.List<Entity> players = new java.util.ArrayList<>();
            for (fastrsc.server.model.player.Player p : regions.players(index())) {
                players.add(world.player(p));
            }
            sb.append(stringifyEntities("Players", players)).append("\n");
        }
        if (debugNpcs) {
            java.util.List<Entity> npcs = new java.util.ArrayList<>();
            for (fastrsc.server.model.Npc n = regions.firstNpc(index()); n != null; n = regions.next(n)) {
                npcs.add(world.npc(n));
            }
            sb.append(stringifyEntities("Npcs", npcs)).append("\n");
        }
        if (debugItems) {
            java.util.List<Entity> items = new java.util.ArrayList<>();
            for (fastrsc.server.model.GroundItem g : regions.items(index())) {
                items.add(world.groundItem(g));
            }
            sb.append(stringifyEntities("Items", items)).append("\n");
        }
        if (debugObjects) {
            java.util.List<Entity> objects = new java.util.ArrayList<>();
            for (fastrsc.server.model.WorldObject o : regions.objects(index())) {
                objects.add(world.gameObject(o));
            }
            sb.append(stringifyEntities("Objects", objects)).append("\n");
        }
        return sb.toString();
    }

    /** Region.java:164-171. */
    private static String stringifyEntities(String title, Collection<? extends Entity> entities) {
        StringBuilder sb = new StringBuilder(2000);
        sb.append(title).append(":\n");
        for (Entity entity : entities) {
            sb.append("\t").append(entity).append("\n");
        }
        return sb.toString();
    }

    /** Region.java:204-206: the first object on the tile, of either kind. */
    public GameObject getGameObject(Point location) {
        return getGameObject(location, -1);
    }

    /**
     * Region.java:208-210: the first scenery on the tile. Upstream also leaves out an object invisible to the
     * entity, and no object is (Entity.java:181-183).
     */
    public GameObject getGameObject(Point location, Entity entity) {
        return getGameObject(location, 0);
    }

    /** Region.java:194-202: of the type, or of either for -1; only this region's objects. */
    private GameObject getGameObject(Point location, int type) {
        for (fastrsc.server.model.WorldObject o : world.engine().regions.objects(index())) {
            if (!o.removed() && o.x() == location.getX() && o.y() == location.getY() && (type == -1 || o.type() == type)) {
                return world.gameObject(o);
            }
        }
        return null;
    }
}
