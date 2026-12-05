package fastrsc.content.plugins.authentic.quests.members.legendsquest.mechanism;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.event.DelayedEvent;
import fastrsc.content.api.event.SingleEvent;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;
import fastrsc.content.api.util.rsc.DataConversions;
import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;

import java.util.concurrent.TimeUnit;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;
import fastrsc.content.runtime.Detached;

public class LegendsQuestBullRoarer implements OpInvTrigger {
	private static final Logger LOGGER = LogManager.getLogger(LegendsQuestBullRoarer.class);
	private boolean inKharaziJungle(Player player) {
		return player.getLocation().inBounds(338, 869, 477, 908);
	}

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		return item.getCatalogId() == ItemId.BULL_ROARER.id();
	}

	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		if (item.getCatalogId() == ItemId.BULL_ROARER.id()) {
			mes(script, "You start to swing the bullroarer above your head.");
			delay(script, 2);
			mes(script, "You feel a bit silly at first, but soon it makes an interesting sound.");
			delay(script, 2);
			if (inKharaziJungle(player)) {
				mes(script, "You see some movement in the trees...");
				delay(script, 2);
				attractNatives(script, player);
			} else {
				mes(script, "Nothing much seems to happen though.");
				delay(script, 2);
				Npc forester = ifnearvisnpc(script, player, NpcId.JUNGLE_FORESTER.id(), 10);
				if (forester != null) {
					npcsay(script, player, forester, "You might like to use that when you get into the ",
						"Kharazi jungle, it might attract more natives...");
				}
			}
		}
	}

	private void attractNatives(Script script, Player player) {
		int controlRandom = DataConversions.getRandom(script).nextInt(4);
		if (controlRandom == 0) {
			mes(script, "...but nothing else much seems to happen.");
			delay(script, 2);
		} else if (controlRandom >= 1 && controlRandom <= 2) {
			mes(script, "...and a tall, dark, charismatic looking native approaches you.");
			delay(script, 2);
			Npc gujuo = ifnearvisnpc(script, player, NpcId.GUJUO.id(), 15);
			if (gujuo == null) {
				gujuo = addnpc(player.getWorld(), NpcId.GUJUO.id(), player.getX(), player.getY());
				delayedRemoveGujuo(player, gujuo);
			}
			if (gujuo != null) {
				gujuo.resetPath();
				gujuo.teleport(player.getX(), player.getY());
				gujuo.initializeTalkScript(player);
				delay(script);
				npcWalkFromPlayer(player, gujuo);
			}
		} else if (controlRandom == 3) {
			Npc nativeNpc = ifnearvisnpc(script, player, 5, NpcId.OOMLIE_BIRD.id(), NpcId.KARAMJA_WOLF.id(), NpcId.JUNGLE_SPIDER.id(), NpcId.JUNGLE_SAVAGE.id());
			if (nativeNpc != null) {
				mes(script, "...and a nearby " + (nativeNpc.getDef().getName().contains("bird") ? nativeNpc.getDef().getName() : "Kharazi " + nativeNpc.getDef().getName().toLowerCase()) + " takes a sudden dislike to you.");
				delay(script, 2);
				nativeNpc.setChasing(player);
				mes(script, "And attacks...");
				delay(script);
			} else {
				attractNatives(script, player);
			}
		}
	}

	private void delayedRemoveGujuo(Player player, Npc n) {
		try {
			player.getWorld().getServer().getGameEventHandler().add(new DelayedEvent(player.getWorld(), null, (int)TimeUnit.SECONDS.toMillis(150), "Delayed Remove Gujuo") {
				@Override
				public void run() {
					if (!player.isLoggedIn() || player.isRemoved()) {
						n.remove();
						stop();
						return;
					}
					if (n.isRemoved()) {
						stop();
						return;
					}
					if (!inKharaziJungle(player)) {
						n.remove();
						stop();
						return;
					}
					int yell = DataConversions.random(Detached.NO_SCRIPT, 0, 3);
					if (yell == 0) {
						Detached.npcsay(player, n, "I am tired Bwana, I must go and rest...");
					}
					if (yell == 1) {
						Detached.npcsay(player, n, "I must visit my people now...");
					} else if (yell == 2) {
						Detached.npcsay(player, n, "I must go and hunt now Bwana..");
					} else if (yell == 3) {
						Detached.npcsay(player, n, "I have to collect herbs now Bwana...");
					} else {
						Detached.npcsay(player, n, "I have work to do Bwana, I may see you again...");
					}
					getWorld().getServer().getGameEventHandler().add(new SingleEvent(player.getWorld(), null, n.getConfig().GAME_TICK * 3, "Legends Quest Gujuo Disappears") {
						public void action() {
							if (player != null)
								player.message("Gujuo disapears into the Kharazi jungle as swiftly as he appeared...");
							if(n != null)
								n.remove();
						}
					});
					stop();
				}
			});
		} catch (Exception e) {
			LOGGER.catching(e);
		}
	}
}
