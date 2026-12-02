package fastrsc.content.api.event.custom;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.event.rsc.GameTickEvent;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;
import fastrsc.content.api.util.rsc.MessageType;
import fastrsc.server.rng.Stream;
import java.util.ArrayList;
import java.util.StringJoiner;

/**
 * Upstream's {@code HolidayDropEvent} (com/openrsc/server/event/custom/HolidayDropEvent.java): once an
 * hour, one of its items on every walkable tile of a scattered grid over the surface. The drop draws on
 * (holiday-drop, the world), as the reference scopes it (reference HolidayDropEvent.java:51-55,
 * {@code Rng.scope(Streams.HOLIDAY_DROP, 0)}).
 */
public class HolidayDropEvent extends HourlyEvent {

    private final ArrayList<Integer> items;


    /** HolidayDropEvent.java:19-21. */
    public HolidayDropEvent(World world, int lifeTime, ArrayList<Integer> items) {
        this(world, lifeTime, 0, items);
    }

    /**
     * HolidayDropEvent.java:23-31. Upstream's private constructor takes an event message too, which every
     * caller passes as null, so the message to every player (:80-84) is never sent.
     */
    public HolidayDropEvent(World world, int lifeTime, int minute, ArrayList<Integer> items) {
        super(world, lifeTime, minute, "Holiday Drop Event");
        this.items = items;
    }

    /** HolidayDropEvent.java:33-46: on Entrana, with custom sprites, no Halloween cracker and no present. */
    private boolean isEntranaBlocked(World world, int x, int y, int itemCatalogId) {
        if (!(x > 394 && x < 443 && y > 524 && y < 575)) {
            return false;
        }
        if (world.getServer().getConfig().WANT_CUSTOM_SPRITES) {
            if (itemCatalogId == ItemId.HALLOWEEN_CRACKER.id() || itemCatalogId == ItemId.PRESENT.id()) {
                return true;
            }
        }
        return false;
    }

    /**
     * HolidayDropEvent.java:48-79. Each grid point draws its item, walkable or not, then the step to the
     * next; each row draws the step to the next row. Admins are told the count.
     */
    @Override
    public void action() {
        Stream rng = getWorld().engine().streams.stream(fastrsc.server.rng.Purpose.HOLIDAY_DROP, 0);
        int totalItemsDropped = 0;
        for (int y = 96; y < 912; ) {
            for (int x = 1; x < 770; ) {
                final int traversal = getWorld().getTile(x, y).traversalMask;
                final boolean isBlocking = traversal != 0;
                int curItemCatalogId = getItems().get(random(rng, 0, getItems().size() - 1));
                if (!isBlocking) {
                    if (!isEntranaBlocked(getWorld(), x, y, curItemCatalogId)) {
                        getWorld().registerItem(new GroundItem(getWorld(), curItemCatalogId, x, y, 1, (Player) null));
                        totalItemsDropped++;
                    }
                }
                x += random(rng, 14, 28);
            }
            y += random(rng, 2, 5);
        }
        for (final Player p : getWorld().getPlayers()) {
            if (!p.isAdmin()) {
                continue;
            }
            p.playerServerMessage(MessageType.QUEST, getWorld().getServer().getConfig().MESSAGE_PREFIX + "Dropped " + totalItemsDropped
                    + " of item IDs: " + join(getItems()));
        }
    }

    /** {@code DataConversions.random(low, high)} (DataConversions.java:493-495) on the drop's stream. */
    private static int random(Stream rng, int low, int high) {
        return low + rng.nextInt(high - low + 1);
    }

    /** {@code StringUtils.join(items, ", ")}: each item's {@code toString}. */
    private static String join(ArrayList<Integer> items) {
        StringJoiner s = new StringJoiner(", ");
        for (Integer i : items) {
            s.add(String.valueOf(i));
        }
        return s.toString();
    }

    public ArrayList<Integer> getItems() {
        return items;
    }

    /** HolidayDropEvent.java:91-97. */
    public static boolean isOccurring(Player player) {
        for (GameTickEvent event : player.getWorld().getServer().getGameEventHandler().getEvents()) {
            if (!(event instanceof HolidayDropEvent)) {
                continue;
            }
            return true;
        }
        return false;
    }
}
