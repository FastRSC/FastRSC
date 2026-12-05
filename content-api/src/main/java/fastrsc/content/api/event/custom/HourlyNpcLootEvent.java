package fastrsc.content.api.event.custom;

import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.util.rsc.MessageType;

/**
 * Upstream's {@code HourlyNpcLootEvent} (event/custom/HourlyNpcLootEvent.java): an NPC loot event each hour, handed its
 * lifetime in minutes, as the loot event reads it (NpcLootEvent.java:156, :170). Upstream hands it milliseconds (:46),
 * which it multiplies again as minutes in {@code int}: ten minutes last about 19 days, and one, two or fifteen wrap
 * negative and end at once; a deliberate deviation (design §2, U44).
 */
public class HourlyNpcLootEvent extends HourlyEvent {

    private final Point location;
    private final int npcId;
    private final int npcAmount;
    private final int itemId;
    private final int itemAmount;
    private final int npcLifetime;
    private final String eventMessage;

    /** HourlyNpcLootEvent.java:34-43. */
    public HourlyNpcLootEvent(World world, int lifeTime, String eventMessage, Point location, int npcId, int npcAmount, int itemId, int itemAmount,
            int npcLifeTime) {
        super(world, lifeTime, "Hourly NPC Loot Event");
        this.location = location;
        this.npcId = npcId;
        this.npcAmount = npcAmount;
        this.itemId = itemId;
        this.itemAmount = itemAmount;
        this.npcLifetime = npcLifeTime;
        this.eventMessage = eventMessage;
    }

    /** HourlyNpcLootEvent.java:45-51. */
    @Override
    public void action() {
        getWorld().getServer().getGameEventHandler().add(new NpcLootEvent(getWorld(), getLocation(), getNpcId(), getNpcAmount(), itemId,
                itemAmount, getNpcLifetime()));
        if (eventMessage != null) {
            for (Player p : getWorld().getPlayers()) {
                ActionSender.sendMessage(p, null, MessageType.QUEST, eventMessage, 0, null);
            }
        }
    }

    public Point getLocation() {
        return location;
    }

    public int getNpcId() {
        return npcId;
    }

    public int getNpcAmount() {
        return npcAmount;
    }

    public int getNpcLifetime() {
        return npcLifetime;
    }
}
