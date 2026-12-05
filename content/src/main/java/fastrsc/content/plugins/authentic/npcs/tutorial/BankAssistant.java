package fastrsc.content.plugins.authentic.npcs.tutorial;

import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.runtime.Script;

public class BankAssistant implements
	TalkNpcTrigger {
	/**
	 * Tutorial island bank assistant
	 */

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		npcsay(script, player, n, "Hello welcome to the bank of runescape",
			"You can deposit your items in banks",
			"This allows you to own much more equipment",
			"Than can be fitted in your inventory",
			"It will also keep your items safe",
			"So you won't lose them when you die",
			"You can withdraw deposited items from any bank in the world");
		if (player.getCache().hasKey("tutorial")
			&& player.getCache().getInt("tutorial") == 55) {
			say(script, player, n, "Can I access my bank account please?");
			npcsay(script, player, n, player.getText("BankersRegularCertainly"));
			player.setAccessingBank(true);
			ActionSender.showBank(player);
			player.getCache().set("tutorial", 60);
		} else {
			npcsay(script, player, n, "Now proceed through the next door");
			int menu = multi(script, player, n, "Can I access my bank account please?",
				"Okay thankyou for your help");
			if (menu == 0) {
				npcsay(script, player, n, player.getText("BankersRegularCertainly"));
				player.setAccessingBank(true);
				ActionSender.showBank(player);
			} else if (menu == 1) {
				npcsay(script, player, n, "Not a problem");
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.BANK_ASSISTANT.id();
	}

}
