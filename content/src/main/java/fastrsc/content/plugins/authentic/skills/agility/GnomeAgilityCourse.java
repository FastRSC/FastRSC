package fastrsc.content.plugins.authentic.skills.agility;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;

import java.util.Arrays;
import java.util.HashSet;
import java.util.Set;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class GnomeAgilityCourse implements OpLocTrigger {

	private static final int BALANCE_LOG = 655;
	private static final int NET = 647;
	private static final int WATCH_TOWER = 648;
	private static final int ROPE_SWING = 650;
	private static final int LANDING = 649;
	private static final int SECOND_NET = 653;
	private static final int PIPE = 654;

	//private static int[] obstacleOrder = {BALANCE_LOG, NET, WATCH_TOWER, ROPE_SWING, LANDING, SECOND_NET, PIPE};
	private static Set<Integer> obstacles = new HashSet<Integer>(Arrays.asList(BALANCE_LOG, NET, WATCH_TOWER, ROPE_SWING, LANDING, SECOND_NET));
	private static Integer lastObstacle = PIPE;

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return inArray(obj.getID(), BALANCE_LOG, NET, WATCH_TOWER, ROPE_SWING, LANDING, SECOND_NET, PIPE);
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (config(script).WANT_FATIGUE) {
			if (config(script).STOP_SKILLING_FATIGUED >= 1
				&& player.getFatigue() >= player.MAX_FATIGUE && !inArray(obj.getID(), WATCH_TOWER, ROPE_SWING, LANDING)) {
				player.message("you are too tired to train");
				return;
			}
		}
		Npc gnomeTrainer;
		switch (obj.getID()) {
			case BALANCE_LOG:
				player.message("you stand on the slippery log");
				boundaryTeleport(player, Point.location(692, 494));
				delay(script);
				teleport(player, 692, 495);
				delay(script);
				boundaryTeleport(player, Point.location(692, 496));
				delay(script);
				boundaryTeleport(player, Point.location(692, 497));
				delay(script);
				boundaryTeleport(player, Point.location(692, 498));
				delay(script);
				boundaryTeleport(player, Point.location(692, 499));
				delay(script);
				player.message("and walk across");
				player.incExp(Skill.AGILITY.id(), 30, true);
				AgilityUtils.completedObstacle(player, obj.getID(), obstacles, lastObstacle, 150);
				return;
			case NET:
				gnomeTrainer = ifnearvisnpc(script, player, NpcId.GNOME_TRAINER_STARTINGNET.id(), 10);
				if (gnomeTrainer != null && !AgilityUtils.hasDoneObstacle(player, NET, obstacles)) {
					npcsay(script, player, gnomeTrainer, "move it, move it, move it");
				}
				player.message("you climb the net");
				delay(script, 3);
				teleport(player, 692, 1448);
				player.message("and pull yourself onto the platform");
				player.incExp(Skill.AGILITY.id(), 30, true);
				AgilityUtils.completedObstacle(player, obj.getID(), obstacles, lastObstacle, 150);
				return;
			case WATCH_TOWER:
				gnomeTrainer = ifnearvisnpc(script, player, NpcId.GNOME_TRAINER_PLATFORM.id(), 10);
				if (gnomeTrainer != null && !AgilityUtils.hasDoneObstacle(player, WATCH_TOWER, obstacles)) {
					npcsay(script, player, gnomeTrainer, "that's it, straight up, no messing around");
				}
				player.message("you pull yourself up the tree");
				delay(script, 2);
				teleport(player, 693, 2394);
				player.message("to the platform above");
				player.incExp(Skill.AGILITY.id(), 30, true);
				AgilityUtils.completedObstacle(player, obj.getID(), obstacles, lastObstacle, 150);
				return;
			case ROPE_SWING:
				player.message("you reach out and grab the rope swing");
				delay(script, 2);
				player.message("you hold on tight");
				delay(script, 4);
				teleport(player, 685, 2396);
				player.message("and swing to the oppisite platform");
				player.incExp(Skill.AGILITY.id(), 30, true);
				AgilityUtils.completedObstacle(player, obj.getID(), obstacles, lastObstacle, 150);
				return;
			case LANDING:
				player.message("you hang down from the tower");
				delay(script, 2);
				teleport(player, 683, 506);
				player.message("and drop to the floor");
				say(script, player, null, "ooof");
				player.incExp(Skill.AGILITY.id(), 30, true);
				AgilityUtils.completedObstacle(player, obj.getID(), obstacles, lastObstacle, 150);
				return;
			case SECOND_NET:
				// a deliberate deviation (design §2, U189): Jagex's pick here, the lowest index within 8 tiles, as the
				// recordings show; upstream's takes the last in view order within 9 (`GnomeAgilityCourse.java:109`).
				gnomeTrainer = lowestnearvisnpc(script, player, NpcId.GNOME_TRAINER_ENDINGNET.id(), 8);
				if (gnomeTrainer != null && !AgilityUtils.hasDoneObstacle(player, SECOND_NET, obstacles)) {
					npcsay(script, player, gnomeTrainer, "my granny can move faster than you");
				}
				player.message("you take a few steps back");
				delay(script);
				player.setLocation(Point.location(683, 505));
				player.message("and run towards the net");
				delay(script);
				teleport(player, 683, 501);
				player.incExp(Skill.AGILITY.id(), 30, true);
				AgilityUtils.completedObstacle(player, obj.getID(), obstacles, lastObstacle, 150);
				return;
			case PIPE:
				mes(script, "you squeeze into the pipe");
				delay(script, 3);
				mes(script, "and shuffle down into it");
				delay(script, 3);
				teleport(player, 683, 494);
				// a deliberate deviation (design §2, U189): Jagex's pick here, the lowest index within 8 tiles, as the
				// recordings show; upstream's takes the last in view order within 9 (`GnomeAgilityCourse.java:128`).
				gnomeTrainer = lowestnearvisnpc(script, player, NpcId.GNOME_TRAINER_ENTRANCE.id(), 8);
				if (gnomeTrainer != null && !AgilityUtils.hasDoneObstacle(player, PIPE, obstacles)) {
					npcsay(script, player, gnomeTrainer, "that's the way, well done");
				}
				player.incExp(Skill.AGILITY.id(), 30, true);
				AgilityUtils.completedObstacle(player, obj.getID(), obstacles, lastObstacle, 150);
				return;
		}
	}
}
