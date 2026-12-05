package fastrsc.content.api.model.entity;

import fastrsc.content.api.external.ItemDefinition;
import fastrsc.content.api.external.ItemLoc;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;

/**
 * Upstream's {@code GroundItem} (com/openrsc/server/model/entity/GroundItem.java), as ported content
 * reaches it: a view over the engine's ground item, which {@link World#groundItem} makes once per item.
 */
public class GroundItem extends Entity {

    private fastrsc.server.model.GroundItem g;

    /** The view of an engine ground item. */
    public GroundItem(World world, fastrsc.server.model.GroundItem g) {
        super(world);
        this.g = g;
        g.content = this;
    }

    /** The engine's ground item. */
    public fastrsc.server.model.GroundItem engine() {
        return g;
    }

    @Override
    public int getID() {
        return g.id;
    }

    @Override
    public Point getLocation() {
        return Point.location(g.x, g.y);
    }

    /** GroundItem.java:103-105. */
    public boolean isOn(int x, int y) {
        return x == getX() && y == getY();
    }

    /** GroundItem.java:181-183. */
    public long getOwnerUsernameHash() {
        return g.owner;
    }

    /** GroundItem.java:185-187. */
    public boolean getNoted() {
        return g.noted;
    }

    /** Entity.java:116-118: never set for scenery or a ground item, so 0 (Entity.java:20). */
    @Override
    public int getIndex() {
        return 0;
    }

    @Override
    public boolean isRemoved() {
        return g.removed;
    }


    /** GroundItem.java:40-42. */
    public GroundItem(World world, int id, int x, int y, int amount, Player owner) {
        this(world, id, x, y, amount, owner, false);
    }

    /**
     * GroundItem.java:52-74: on the ground from its making, the game clock its spawn time. An item that
     * neither stacks nor is noted lies as one, and one with no definition as none (GroundItem.java:197-205).
     */
    public GroundItem(World world, int id, int x, int y, int amount, Player owner, boolean noted) {
        super(world);
        fastrsc.content.api.external.ItemDefinition def = world.getServer().getEntityHandler().getItemDef(id);
        int laid = def == null ? 0 : def.isStackable() || noted ? amount : 1;
        this.g = world.engine().placeItem(id, laid, noted, owner == null ? null : owner.engine(), x, y);
        g.content = this;
        // Laid by a script, or an event a script made, that acts for a player: taken to have left that player's pack
        // (docs/item-integrity.md §14).
        fastrsc.server.model.player.Player acting = fastrsc.content.runtime.Script.acting();
        if (acting != null) {
            world.engine().left(g, acting, fastrsc.server.audit.AuditLog.LAID);
        }
    }

    /**
     * GroundItem.java:76-82: a world spawn, nobody's, its amount the spawn's and never noted, in its region unless
     * {@code restrict_item_id} keeps it out (the engine's {@code placeSpawn}).
     */
    public GroundItem(World world, ItemLoc loc) {
        super(world);
        this.g = world.engine().placeSpawn(new fastrsc.world.spawn.ItemLoc(loc.getId(), loc.getX(), loc.getY(), loc.getAmount(),
                loc.getRespawnTime()));
        g.content = this;
    }

    /** GroundItem.java:173-175. */
    public ItemDefinition getDef() {
        return getWorld().getServer().getEntityHandler().getItemDef(getID());
    }

    /** GroundItem.java:177-179: the world spawn it stands for, null for a drop. */
    public ItemLoc getLoc() {
        fastrsc.world.spawn.ItemLoc l = g.loc;
        return l == null ? null : new ItemLoc(l.id(), l.x(), l.y(), l.amount(), l.respawnTime());
    }

    /** GroundItem.java:193-195. */
    public int getAmount() {
        return g.amount;
    }

    /** GroundItem.java:168-171. */
    @Override
    public String toString() {
        return "Item(" + getID() + ", " + getAmount() + ") location = " + getLocation().toString();
    }

    /**
     * GroundItem.java:132-145, the engine's ({@code GameWorld.unregisterItem}). Taken away by a script, or an event a
     * script made, that acts for a player, it is that player's take (docs/item-integrity.md §14), whether the script
     * then gives it, or what it makes of it, to the player or uses it up where it lies: linked to the player it left as
     * the engine's take is, a deliberate deviation (design §2, D-handovers-saved-together). Upstream saves neither
     * (PotFlour.java:76-77, GnomeBall.java:249-250).
     */
    public void remove() {
        fastrsc.server.model.GameWorld world = getWorld().engine();
        boolean lying = !g.removed;
        world.unregisterItem(g);
        fastrsc.server.model.player.Player acting = fastrsc.content.runtime.Script.acting();
        if (lying && g.removed && acting != null) {
            world.took(acting, g);
        }
    }
}
