package fastrsc.content.api.event.custom;

import fastrsc.content.api.event.SingleEvent;
import fastrsc.content.api.external.ItemDefinition;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;
import fastrsc.content.api.net.rsc.ActionSender;

/**
 * Upstream's {@code NpcLootEvent} (event/custom/NpcLootEvent.java): NPCs spawned round a point, one of them the prize,
 * whose killer wins the loot. The lifetime is in minutes, multiplied in {@code int} as upstream does (:162, :175).
 */
public class NpcLootEvent extends SingleEvent {

    private final Point location;
    private final int npcId;
    private final int npcAmount;
    private final int itemId;
    private final int itemAmount;
    private final int npcLifetime;
    private Npc lootNpc;

    /** NpcLootEvent.java:30-38. */
    public NpcLootEvent(World world, Point location, int npcId, int npcAmount, int itemId, int itemAmount, int npcLifeTime) {
        super(world, null, 0, "NPC Loot Event");
        this.location = location;
        this.npcId = npcId;
        this.npcAmount = npcAmount;
        this.itemId = itemId;
        this.itemAmount = itemAmount;
        this.npcLifetime = npcLifeTime;
    }

    /**
     * NpcLootEvent.java:41-63: the prize NPC's killer gets the loot under it, one stack or {@code itemAmount} piles of
     * {@code itemAmount} each, and every player hears who won.
     */
    public void onLootNpcDeath(Player player, Npc n) {
        if (!n.equals(lootNpc)) {
            return;
        }
        String npcName = n.getDef().getName();
        ItemDefinition itemDef = player.getWorld().getServer().getEntityHandler().getItemDef(itemId);
        if (itemDef.isStackable()) {
            getWorld().registerItem(new GroundItem(player.getWorld(), itemId, n.getX(), n.getY(), itemAmount, player));
        } else {
            for (int i = 0; i < itemAmount; i++) {
                getWorld().registerItem(new GroundItem(player.getWorld(), itemId, n.getX(), n.getY(), itemAmount, player));
            }
        }
        for (Player informee : getWorld().getPlayers()) {
            informee.message(player.getConfig().MESSAGE_PREFIX + player.getUsername() + " has killed the special " + npcName
                    + " and won: " + itemDef.getName() + " x" + itemAmount);
        }
        ActionSender.sendBox(player, "You have killed the special " + npcName + "! % Remember to loot your winnings of " + itemAmount
                + " " + itemDef.getName(), false);
        lootNpc = null;
        stop();
    }

    /**
     * NpcLootEvent.java:87-177: the NPCs placed on a square spiral out from the point, each tile in the world and not
     * blocked (traversal bit 64) taking one, which never respawns and is removed after the lifetime; the prize is the
     * {@code prizeIndex}th tile scanned, none if that tile was skipped. The event ends after the lifetime.
     */
    public void action() {
        // random(0, npcAmount - 1) on the world's npc-loot-event stream, as the reference scopes it (reference
        // NpcLootEvent.java:90-91).
        int prizeIndex = getWorld().engine().streams.stream("npc-loot-event", 0).nextInt(npcAmount);
        int x = 0;
        int y = 0;
        int baseX = location.getX();
        int baseY = location.getY();
        int nextX = 0;
        int nextY = 0;
        int dX = 0;
        int dY = 0;
        int minX = 0;
        int minY = 0;
        int maxX = 0;
        int maxY = 0;
        for (int scanned = 0; scanned < npcAmount; scanned++) {
            if (dX < 0) {
                x -= 1;
                if (x == minX) {
                    dX = 0;
                    dY = nextY;
                    if (dY < 0) {
                        minY -= 1;
                    } else {
                        maxY += 1;
                    }
                    nextX = 1;
                }
            } else if (dX > 0) {
                x += 1;
                if (x == maxX) {
                    dX = 0;
                    dY = nextY;
                    if (dY < 0) {
                        minY -= 1;
                    } else {
                        maxY += 1;
                    }
                    nextX = -1;
                }
            } else {
                if (dY < 0) {
                    y -= 1;
                    if (y == minY) {
                        dY = 0;
                        dX = nextX;
                        if (dX < 0) {
                            minX -= 1;
                        } else {
                            maxX += 1;
                        }
                        nextY = 1;
                    }
                } else if (dY > 0) {
                    y += 1;
                    if (y == maxY) {
                        dY = 0;
                        dX = nextX;
                        if (dX < 0) {
                            minX -= 1;
                        } else {
                            maxX += 1;
                        }
                        nextY = -1;
                    }
                } else {
                    minY -= 1;
                    dY = -1;
                    nextX = 1;
                }
            }
            if (getWorld().withinWorld(baseX + x, baseY + y)) {
                if ((getWorld().getTile(new Point(baseX + x, baseY + y)).traversalMask & 64) == 0) {
                    final Npc n = new Npc(getWorld(), npcId, baseX + x, baseY + y, baseX + x - 20, baseX + x + 20, baseY + y - 20,
                            baseY + y + 20);
                    n.setShouldRespawn(false);
                    getWorld().registerNpc(n);
                    getWorld().getServer().getGameEventHandler().add(new SingleEvent(getWorld(), null, npcLifetime * 60000,
                            "NPC Loot Delayed Remover") {
                        @Override
                        public void action() {
                            n.remove();
                        }
                    });
                    if (scanned == prizeIndex) {
                        n.addDeathListener(this);
                        this.lootNpc = n;
                    }
                }
            }
        }
        getWorld().getServer().getGameEventHandler().add(new SingleEvent(getWorld(), null, npcLifetime * 60000, "NPC Loot Stop Event") {
            @Override
            public void action() {
                lootNpc = null;
                stop();
            }
        });
    }
}
