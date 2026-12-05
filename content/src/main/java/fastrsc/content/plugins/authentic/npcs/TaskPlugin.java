package fastrsc.content.plugins.authentic.npcs;

import fastrsc.content.api.content.achievement.Achievement;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.plugins.menu.Menu;
import fastrsc.content.api.plugins.menu.Option;

import java.util.ArrayList;
import fastrsc.content.runtime.Script;

public class TaskPlugin implements TalkNpcTrigger, OpLocTrigger {

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		ArrayList<Achievement> availableTasks = player.getWorld().getServer().getAchievementSystem().getAvailableQuestsForEntity(player, obj);
		if (availableTasks.size() > 1) {
			player.message("You can get multiple tasks from this object");
			Menu menu = new Menu();
			for (Achievement task : availableTasks) {
				menu.addOption(new Option(task.getName()) {
					@Override
					public void action() {
						//AchievementSystem.triggerTask(player, obj, task);
					}
				});
			}
			menu.showMenu(script, player);
		} else if (availableTasks.size() == 1) {
			//AchievementSystem.triggerTask(player, obj, availableTasks.get(0));
		}

	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		ArrayList<Achievement> availableTasks = player.getWorld().getServer().getAchievementSystem().getAvailableQuestsForEntity(player, n);
		if (availableTasks.size() > 1) {
			player.message("You can get multiple tasks from this character");
			Menu menu = new Menu();
			for (Achievement task : availableTasks) {
				menu.addOption(new Option(task.getName()) {
					@Override
					public void action() {
						//AchievementSystem.triggerTask(p, n, task);
					}
				});
			}
			menu.showMenu(script, player);
		} else if (availableTasks.size() == 1) {
			//AchievementSystem.triggerTask(p, n, availableTasks.get(0));
		}
	}

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return player.getWorld().getServer().getAchievementSystem().getAvailableQuestsForEntity(player, obj).size() > 0;
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return player.getWorld().getServer().getAchievementSystem().getAvailableQuestsForEntity(player, n).size() > 0;
	}
}
