package fastrsc.content.api.model;

import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.WorldObject;
import fastrsc.server.view.ViewUpdater;
import java.util.ArrayList;
import java.util.Collection;
import java.util.LinkedHashSet;
import java.util.List;

/** Upstream's {@code ViewArea} (model/ViewArea.java): what is around a mob, over the engine's regions. */
public class ViewArea {

    private final World world;
    private final fastrsc.server.model.Mob mob;

    public ViewArea(World world, fastrsc.server.model.Mob mob) {
        this.world = world;
        this.mob = mob;
    }

    /** ViewArea.java:20-22, {@code RegionManager.getLocalObjects}. */
    public Collection<GameObject> getGameObjectsInView() {
        List<GameObject> out = new ArrayList<>();
        for (WorldObject o : ViewUpdater.objectsInView(world.engine(), mob)) {
            out.add(world.gameObject(o));
        }
        return out;
    }

    /**
     * ViewArea.java:28-30, {@code RegionManager.getLocalNpcs} (RegionManager.java:68-78): the visible
     * regions' NPCs in each region's order, within the view range ({@code Mob.withinRange}, Mob.java:367-372).
     */
    public Collection<Npc> getNpcsInView() {
        GameWorld w = world.engine();
        int viewDistance = w.config.client().viewDistance();
        Point at = Point.location(mob.x, mob.y);
        LinkedHashSet<Npc> out = new LinkedHashSet<>();
        for (int r : ViewUpdater.visibleRegions(viewDistance, mob.x, mob.y)) {
            for (fastrsc.server.model.Npc n = w.regions.firstNpc(r); n != null; n = w.regions.next(n)) {
                if (Point.location(n.x, n.y).withinRange(at, viewDistance * 8 - 1)) {
                    out.add(world.npc(n));
                }
            }
        }
        return out;
    }

    /** ViewArea.java:32-34, {@code RegionManager.getLocalPlayers} (RegionManager.java:50-60): by region, then region order. */
    public Collection<Player> getPlayersInView() {
        java.util.LinkedHashSet<Player> out = new java.util.LinkedHashSet<>();
        for (fastrsc.server.model.player.Player q : ViewUpdater.playersInView(world.engine(), mob.x, mob.y)) {
            out.add(world.player(q));
        }
        return out;
    }

    /** ViewArea.java:36-43: the first in view on the tile that is not a boundary. */
    public GameObject getGameObject(Point location) {
        WorldObject o = ViewUpdater.objectInView(world.engine(), mob, location.getX(), location.getY(), false, 0);
        return o == null ? null : world.gameObject(o);
    }

    /** ViewArea.java:45-52. */
    public GameObject getGameObject(int id, int x, int y) {
        WorldObject o = ViewUpdater.objectOfIdInView(world.engine(), mob, id, x, y);
        return o == null ? null : world.gameObject(o);
    }

    /**
     * ViewArea.java:24-26, {@code RegionManager.getLocalGroundItems} (RegionManager.java:102-112): the visible regions'
     * ground items in each region's order, within the view distance's 8-tile cells.
     */
    public Collection<GroundItem> getItemsInView() {
        GameWorld w = world.engine();
        int viewDistance = w.config.client().viewDistance();
        Point at = Point.location(mob.x, mob.y);
        LinkedHashSet<GroundItem> out = new LinkedHashSet<>();
        for (int r : ViewUpdater.visibleRegions(viewDistance, mob.x, mob.y)) {
            for (fastrsc.server.model.GroundItem g : w.regions.items(r)) {
                if (Point.location(g.x, g.y).withinGridRange(at, viewDistance)) {
                    out.add(world.groundItem(g));
                }
            }
        }
        return out;
    }

    /** ViewArea.java:67-74: the first in view on the tile. */
    public GroundItem getGroundItem(Point location) {
        for (GroundItem o : getItemsInView()) {
            if (o.getLocation().equals(location)) {
                return o;
            }
        }
        return null;
    }
}
