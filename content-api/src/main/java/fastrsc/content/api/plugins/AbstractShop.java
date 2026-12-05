package fastrsc.content.api.plugins;

import fastrsc.content.api.model.Shop;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.world.World;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.triggers.OpNpcTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.util.rsc.MessageType;
import fastrsc.content.runtime.Script;

/** Upstream's {@code AbstractShop} (com/openrsc/server/plugins/AbstractShop.java): core code every shop plugin runs as its own. */
public abstract class AbstractShop implements OpNpcTrigger, TalkNpcTrigger {

    public abstract Shop[] getShops(World world);

    public abstract boolean isMembers();

    public abstract Shop getShop();

    /** AbstractShop.java:20-41: the shop screen on a right-click trade, where the world has it. */
    public void onOpNpc(Script script, Player player, Npc n, String command) {
        Npc storeOwner = player.getWorld().getNpc(n.getID(),
                player.getX() - 2, player.getX() + 2,
                player.getY() - 2, player.getY() + 2);
        if (storeOwner == null) return;
        if (!player.getWorld().getServer().getConfig().MEMBER_WORLD
                && player.getWorld().getServer().getEntityHandler().getNpcDef(n.getID()).isMembers()) {
            player.message("you must be on a members' world to do that");
            return;
        }
        if (command.equalsIgnoreCase("Trade") && player.getConfig().RIGHT_CLICK_TRADE) {
            if (!player.getQolOptOut()) {
                Shop shop = getShop();
                player.setAccessingShop(shop);
                ActionSender.showShop(player, shop);
            } else {
                player.playerServerMessage(MessageType.QUEST, "Right click trading is a QoL feature which you are opted out of.");
                player.playerServerMessage(MessageType.QUEST, "Consider using an original RSC client so that you don't see the option.");
            }
        }
    }

    /** AbstractShop.java:43-46. */
    public boolean blockOpNpc(Player player, Npc n, String command) {
        return blockTalkNpc(player, n);
    }
}
