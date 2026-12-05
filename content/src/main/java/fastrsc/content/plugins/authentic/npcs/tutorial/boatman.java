package fastrsc.content.plugins.authentic.npcs.tutorial;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.event.DelayedEvent;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class boatman implements TalkNpcTrigger {
	/**
	 * Tutorial island boat man - last npc before main land (Lumbridge)
	 */
	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		npcsay(script, player, n, "Hello my job is to take you to the main game area",
			"It's only a short row",
			"I shall take you to the small town of Lumbridge",
			"In the kingdom of Misthalin");
		int menu = multi(script, player, n, "Ok I'm ready to go", "I'm not done here yet");
		if (menu == 0) {
			npcsay(script, player, n, "Lets go then");
			player.message("You have completed the tutorial");
			player.teleport(player.getConfig().RESPAWN_LOCATION_X, player.getConfig().RESPAWN_LOCATION_Y, false);
			if (player.getCache().hasKey("tutorial")) {
				player.getCache().remove("tutorial");
			}
			delay(script, 3);
			player.message("The boat arrives in Lumbridge");
			player.getWorld().sendWorldAnnouncement("New adventurer @gre@" + player.getUsername() + "@whi@ has arrived in lumbridge!");
			ActionSender.sendPlayerOnTutorial(player);
			player.getWorld().getServer().getGameEventHandler().add(
				new DelayedEvent(player.getWorld(), null, 15000, "TellAboutGlobalChat") {
					public void run() {
						player.getSocial().messagePlayerOffTutorialIfTheyAreEligibleForGlobalChat(player);
						stop();
					}
				}
			);

		} else if (menu == 1) {
			npcsay(script, player, n, "Ok come back when you are ready");
		}

	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.BOATMAN.id();
	}

}
