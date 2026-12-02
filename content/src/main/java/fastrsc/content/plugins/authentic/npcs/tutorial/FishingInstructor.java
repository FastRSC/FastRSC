package fastrsc.content.plugins.authentic.npcs.tutorial;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class FishingInstructor implements TalkNpcTrigger {
	/**
	 * Tutorial island fishing instructor
	 */

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if(player.getCache().hasKey("tutorial") && player.getCache().getInt("tutorial") == 40) {
			say(script, player, n, "Hi are you here to tell me how to catch fish?");
			npcsay(script, player, n, "Yes that's right, you're a smart one",
				"Fishing is a useful skill",
				"You can sell high level fish for lots of money",
				"Or of course you can cook it and eat it to heal yourself",
				"Unfortunately you'll have to start off catching shrimps",
				"Till your fishing level gets higher",
				"you'll need this");
			player.message("the fishing instructor gives you a somewhat old looking net");
			give(player, ItemId.NET.id(), 1); // Add a net to the players inventory
			npcsay(script, player, n, "Go catch some shrimp",
				"left click on that sparkling piece of water",
				"While you have the net in your inventory you might catch some fish");
			player.getCache().set("tutorial", 41);
		} else if(player.getCache().hasKey("tutorial") && player.getCache().getInt("tutorial") == 41) {
			npcsay(script, player, n, "Left click on that splashing sparkling water",
					"then you can catch some shrimp");
			if (!player.getCarriedItems().hasCatalogID(ItemId.NET.id(), Optional.of(false))) {
				say(script, player, n, "I have lost my net");
				npcsay(script, player, n, "Hmm a good fisherman doesn't lose his net",
					"Ah well heres another one");
				give(player, ItemId.NET.id(), 1);
			}
		} else if (player.getCache().hasKey("tutorial") && player.getCache().getInt("tutorial") == 42) {
			npcsay(script, player, n, "Well done you can now continue with the tutorial",
					"first You can cook the shrimps on my fire here if you like");
			player.getCache().set("tutorial", 45);
		} else {
			npcsay(script, player, n, "Go through the next door to continue with the tutorial now");
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.FISHING_INSTRUCTOR.id();
	}

}
