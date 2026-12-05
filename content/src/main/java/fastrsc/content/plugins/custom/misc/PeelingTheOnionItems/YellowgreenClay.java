package fastrsc.content.plugins.custom.misc.PeelingTheOnionItems;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;

import static fastrsc.content.api.plugins.Functions.give;
import static fastrsc.content.api.plugins.Functions.multi;
import static fastrsc.content.api.plugins.RuneScript.mes;
import fastrsc.content.runtime.Script;

public class YellowgreenClay implements OpInvTrigger {
	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		mes(script, "Would you like to shape the clay?");
		int multi = multi(script, player, "Yes", "No");
		if (multi == 0) {
			if (player.getLevel(Skill.CRAFTING.id()) < 5) {
				mes(script, "You must have at least level 5 crafting to successfully sculpt Ogre Ears");
				return;
			}
			if (player.getCarriedItems().remove(item) != -1) {
				give(player, ItemId.OGRE_EARS.id(), 1);
				player.incExp(Skill.CRAFTING.id(), 40, true);
				mes(script, "You sculpt the clay into a beautiful pair of ogre ears");
			}
		}
	}

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		return item.getCatalogId() == ItemId.YELLOWGREEN_CLAY.id();
	}
}
