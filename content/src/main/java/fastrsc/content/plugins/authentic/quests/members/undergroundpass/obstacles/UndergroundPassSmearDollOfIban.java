package fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.UseInvTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class UndergroundPassSmearDollOfIban implements UseInvTrigger {

	/**
	 * A underground pass class for preparing the doll of iban.
	 * Smearing (using items on the doll of iban) to finally complete it.
	 **/

	@Override
	public boolean blockUseInv(Player player, Integer invIndex, Item item1, Item item2) {
		return compareItemsIds(item1, item2, ItemId.IBANS_ASHES.id(), ItemId.A_DOLL_OF_IBAN.id())
				|| compareItemsIds(item1, item2, ItemId.IBANS_CONSCIENCE.id(), ItemId.A_DOLL_OF_IBAN.id())
				|| compareItemsIds(item1, item2, ItemId.IBANS_SHADOW.id(), ItemId.A_DOLL_OF_IBAN.id());
	}

	@Override
	public void onUseInv(Script script, Player player, Integer invIndex, Item item1, Item item2) {
		if (compareItemsIds(item1, item2, ItemId.IBANS_ASHES.id(), ItemId.A_DOLL_OF_IBAN.id())) {
			player.message("you rub the ashes into the doll");
			// The trigger's item is still carried at the plugin's first run (design §2, U178).
			var _ = player.getCarriedItems().remove(new Item(ItemId.IBANS_ASHES.id()));
			if (!player.getCache().hasKey("ash_on_doll") && player.getQuestStage(Quests.UNDERGROUND_PASS) == 6) {
				player.getCache().store("ash_on_doll", true);
			}
		}
		else if (compareItemsIds(item1, item2, ItemId.IBANS_CONSCIENCE.id(), ItemId.A_DOLL_OF_IBAN.id())) {
			mes(script, "you crumble the doves skeleton into dust");
			delay(script, 3);
			player.message("and rub it into the doll");
			// The conscience may be gone by the end of the wait, a deliberate deviation (design §2, U182).
			if (player.getCarriedItems().remove(new Item(ItemId.IBANS_CONSCIENCE.id())) == -1) return;
			if (!player.getCache().hasKey("cons_on_doll") && player.getQuestStage(Quests.UNDERGROUND_PASS) == 6) {
				player.getCache().store("cons_on_doll", true);
			}
		}
		else if (compareItemsIds(item1, item2, ItemId.IBANS_SHADOW.id(), ItemId.A_DOLL_OF_IBAN.id())) {
			mes(script, "you pour the strange liquid over the doll");
			delay(script, 3);
			player.message("it seeps into the cotton");
			// The shadow may be gone by the end of the wait, a deliberate deviation (design §2, U182).
			if (player.getCarriedItems().remove(new Item(ItemId.IBANS_SHADOW.id())) == -1) return;
			if (!player.getCache().hasKey("shadow_on_doll") && player.getQuestStage(Quests.UNDERGROUND_PASS) == 6) {
				player.getCache().store("shadow_on_doll", true);
			}
		}
	}
}
