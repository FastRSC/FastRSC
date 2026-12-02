package fastrsc.content.plugins.authentic.skills.agility;

import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.content.ResumableCrossings;
import fastrsc.content.api.content.ResumableCrossings.Crossing;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.util.rsc.Formulae;

import java.util.Arrays;
import java.util.HashSet;
import java.util.Set;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class WildernessAgilityCourse implements OpLocTrigger, ResumableCrossings.Resumer {

	private static final int GATE = 703;
	private static final int SECOND_GATE = 704;
	private static final int WILD_PIPE = 705;
	private static final int WILD_ROPESWING = 706;
	private static final int STONE = 707;
	private static final int LEDGE = 708;
	private static final int VINE = 709;

	private static Set<Integer> obstacles = new HashSet<Integer>(Arrays.asList(WILD_PIPE, WILD_ROPESWING, STONE, LEDGE));
	private static Integer lastObstacle = VINE;

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return inArray(obj.getID(), GATE, SECOND_GATE, WILD_PIPE, WILD_ROPESWING, STONE, LEDGE, VINE);
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		final int failRate = failRate(script);
		if (obj.getID() == GATE) {
			if (getCurrentLevel(player, Skill.AGILITY.id()) < 52) {
				player.message("You need an agility level of 52 to attempt balancing along the ridge");
				return;
			}
			player.message("You go through the gate and try to edge over the ridge");
			delay(script, 2);
			teleport(player, 298, 130);
			delay(script, 2);
			if (failRate == 1) {
				mes(script, "you lose your footing and fall into the wolf pit");
				delay(script, 3);
				teleport(player, 300, 129);
			} else if (failRate == 2) {
				mes(script, "you lose your footing and fall into the wolf pit");
				delay(script, 3);
				teleport(player, 296, 129);
			} else {
				mes(script, "You skillfully balance across the ridge");
				delay(script, 3);
				teleport(player, 298, 125);
				player.incExp(Skill.AGILITY.id(), 50, true);
			}
			return;
		} else if (obj.getID() == SECOND_GATE) {
			player.message("You go through the gate and try to edge over the ridge");
			delay(script, 2);
			teleport(player, 298, 130);
			delay(script, 2);
			if (failRate == 1) {
				mes(script, "you lose your footing and fall into the wolf pit");
				delay(script, 3);
				teleport(player, 300, 129);

			} else if (failRate == 2) {
				mes(script, "you lose your footing and fall into the wolf pit");
				delay(script, 3);
				teleport(player, 296, 129);
			} else {
				mes(script, "You skillfully balance across the ridge");
				delay(script, 3);
				teleport(player, 298, 134);
				player.incExp(Skill.AGILITY.id(), 50, true);
			}
			return;
		}
		if (config(script).WANT_FATIGUE) {
			if (config(script).STOP_SKILLING_FATIGUED >= 1
				&& player.getFatigue() >= player.MAX_FATIGUE && !inArray(obj.getID(), VINE)) {
				player.message("you are too tired to train");
				return;
			}
		}
		boolean passObstacle = succeed(script, player);
		switch (obj.getID()) {
			case WILD_PIPE:
				player.message("You squeeze through the pipe");
				delay(script, 2);
				teleport(player, 294, 112);
				player.incExp(Skill.AGILITY.id(), 50, true);
				AgilityUtils.completedObstacle(player, obj.getID(), obstacles, lastObstacle, 1500);
				return;
			case WILD_ROPESWING:
				player.message("You grab the rope and try and swing across");
				delay(script, 2);
				if (passObstacle) {
					mes(script, "You skillfully swing across the hole");
					delay(script, 3);
					boundaryTeleport(player, Point.location(292, 108));
					player.incExp(Skill.AGILITY.id(), 100, true);
					AgilityUtils.completedObstacle(player, obj.getID(), obstacles, lastObstacle, 1500);
					return;
				} else { // 13 damage on 85hp.
					// 11 damage on 73hp.
					//
					player.message("Your hands slip and you fall to the level below");
					delay(script, 2);
				}
				int damage = (int) Math.round((player.getSkills().getLevel(Skill.HITS.id())) * 0.15D);
				teleport(player, 293, 2942);
				player.message("You land painfully on the spikes");
				say(script, player, null, "ouch");
				player.damage(damage);
				return;
			case STONE:
				player.message("you stand on the stepping stones");
				delay(script, 2);
				if (passObstacle) {
					boundaryTeleport(player, Point.location(293, 105));
					delay(script);
				} else {
					player.message("Your lose your footing and land in the lava");
					teleport(player, 292, 104);
					int lavaDamage = (int) Math.round((player.getSkills().getLevel(Skill.HITS.id())) * 0.21D);
					player.damage(lavaDamage);
					return ;
				}
				boundaryTeleport(player, Point.location(294, 104));
				delay(script);
				boundaryTeleport(player, Point.location(295, 104));
				player.message("and walk across");
				delay(script);
				boundaryTeleport(player, Point.location(296, 105));
				delay(script);
				boundaryTeleport(player, Point.location(297, 106));
				player.incExp(Skill.AGILITY.id(), 80, true);
				AgilityUtils.completedObstacle(player, obj.getID(), obstacles, lastObstacle, 1500);
				return;
			case LEDGE:
				player.message("you stand on the ledge");
				delay(script, 2);
				if (passObstacle) {
					ledge(script, player, 0);
				} else {
					player.message("you lose your footing and fall to the level below");
					delay(script, 2);
					int ledgeDamage = (int) Math.round((player.getSkills().getLevel(Skill.HITS.id())) * 0.25D);
					teleport(player, 298, 2945);
					player.message("You land painfully on the spikes");
					say(script, player, null, "ouch");
					player.damage(ledgeDamage);
				}
				return;
			case VINE:
				player.message("You climb up the cliff");
				delay(script, 2);
				boundaryTeleport(player, Point.location(305, 118));
				delay(script);
				boundaryTeleport(player, Point.location(304, 119));
				delay(script);
				boundaryTeleport(player, Point.location(304, 120));
				player.incExp(Skill.AGILITY.id(), 80, true); // COMPLETION OF THE COURSE.
				AgilityUtils.completedObstacle(player, obj.getID(), obstacles, lastObstacle, 1500);
				return;
		}
	}

	@Override
	public Crossing[] crossings() {
		return new Crossing[] {Crossing.WILDERNESS_LEDGE};
	}

	/** The ledge run on from a step a save caught it at, a deliberate deviation (design §2, D-resumable-crossings). */
	@Override
	public void resume(Script script, Player player, Crossing crossing, int step, Point place) {
		ledge(script, player, step);
	}

	/**
	 * The ledge past its roll from {@code from} (WildernessAgilityCourse.java:149-162): before each step's wait the record
	 * names the next step, and it is cleared as the ledge ends.
	 */
	private static void ledge(Script script, Player player, int from) {
		switch (from) {
			case 0:
				boundaryTeleport(player, Point.location(296, 112));
				ResumableCrossings.reached(player, Crossing.WILDERNESS_LEDGE, 1);
				delay(script);
			case 1:
				player.message("and walk across");
				boundaryTeleport(player, Point.location(297, 112));
				ResumableCrossings.reached(player, Crossing.WILDERNESS_LEDGE, 2);
				delay(script);
			case 2:
				boundaryTeleport(player, Point.location(298, 112));
				ResumableCrossings.reached(player, Crossing.WILDERNESS_LEDGE, 3);
				delay(script);
			case 3:
				boundaryTeleport(player, Point.location(299, 111));
				ResumableCrossings.reached(player, Crossing.WILDERNESS_LEDGE, 4);
				delay(script);
			case 4:
				boundaryTeleport(player, Point.location(300, 111));
				ResumableCrossings.reached(player, Crossing.WILDERNESS_LEDGE, 5);
				delay(script);
			case 5:
				boundaryTeleport(player, Point.location(301, 111));
				player.incExp(Skill.AGILITY.id(), 80, true);
				AgilityUtils.completedObstacle(player, LEDGE, obstacles, lastObstacle, 1500);
				ResumableCrossings.crossed(player);
				break;
			default:
				throw new IllegalArgumentException("step " + from);
		}
	}

	private boolean succeed(Script script, Player player) {
		return Formulae.calcProductionSuccessfulLegacy(script, 52, getCurrentLevel(player, Skill.AGILITY.id()), false, 77, 4);
	}

	private int failRate(Script script) {
		return random(script, 1, 5);
	}
}
