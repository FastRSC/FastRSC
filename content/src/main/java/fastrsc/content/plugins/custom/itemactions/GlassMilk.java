package fastrsc.content.plugins.custom.itemactions;
			
import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;
import fastrsc.content.api.util.rsc.DataConversions; 
import fastrsc.content.api.util.rsc.MessageType;
	
import java.util.Optional;
import java.util.stream.IntStream;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;		

public class GlassMilk implements OpInvTrigger {

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		if (!command.equalsIgnoreCase("drink"))
			return false;

		int id = item.getCatalogId();

		if (id == ItemId.GLASS_MILK.id())
			return true;

		return false;
	}       
			
	@Override	       
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		handleGlassMilk(script, player, item);
	}

	private static void handleGlassMilk(Script script, Player player, Item item) {
		if (player.getCarriedItems().remove(item) == -1) return;
		thinkbubble(script, item);
		player.message("You drink the cold milk");
		give(player, ItemId.BEVERAGE_GLASS.id(), 1);
		// heal constant 4
		healstat(player, Skill.HITS.id(), 2, 0);
	}
}
