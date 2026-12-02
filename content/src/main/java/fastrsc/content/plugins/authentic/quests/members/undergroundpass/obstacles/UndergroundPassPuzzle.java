package fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles;

import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.content.ResumableCrossings;
import fastrsc.content.api.content.ResumableCrossings.Crossing;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class UndergroundPassPuzzle implements OpLocTrigger, ResumableCrossings.Resumer {

	public static int WALK_HERE_ROCK_EAST = 792;
	public static int WALK_HERE_ROCK_WEST = 793;
	public static int FAIL_GRILL = 782;
	public static int LEVER = 801;
	public static int CAGE = 802;

	/**
	 * Tile puzzle grills
	 **/
	public static int[] WORKING_GRILLS = {777, 785, 786, 787, 788, 789, 790, 791};

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return inArray(obj.getID(), WORKING_GRILLS) || obj.getID() == FAIL_GRILL || obj.getID() == WALK_HERE_ROCK_EAST
				|| obj.getID() == WALK_HERE_ROCK_WEST || obj.getID() == LEVER;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (inArray(obj.getID(), WORKING_GRILLS)) {
			moveForward(player, obj);
		}
		else if (obj.getID() == FAIL_GRILL) {
			trap(script, player, obj, obj.getLocation(), 0);
		}
		else if (obj.getID() == WALK_HERE_ROCK_EAST) {
			player.teleport(679, 3447);
		}
		else if (obj.getID() == WALK_HERE_ROCK_WEST) {
			player.teleport(690, 3452);
		}
		else if (obj.getID() == LEVER) {
			mes(script, "you pull on the lever");
			delay(script, 3);
			mes(script, "you hear a loud mechanical churning");
			delay(script, 3);
			GameObject cage_closed = new GameObject(player.getWorld(), Point.location(690, 3449), CAGE, 6, 0);
			GameObject cage_open = new GameObject(player.getWorld(), Point.location(690, 3449), CAGE + 1, 6, 0);
			player.getWorld().registerGameObject(cage_open);
			player.getWorld().delayedSpawnObject(cage_closed.getLoc(), (int) config(script).scaledGameMs(5000));
			player.message("as the huge railing raises to the cave roof");
			player.message("the cage lowers behind you");
			player.teleport(690, 3451);
		}
	}

	@Override
	public Crossing[] crossings() {
		return new Crossing[] {Crossing.UNDERGROUND_PASS_GRILL_TRAP};
	}

	/**
	 * The trap run on from a step a save caught it at, a deliberate deviation (design §2, D-resumable-crossings): the grill
	 * it opens is the one on the record's tile, and none is opened when that tile holds no trap grill now.
	 */
	@Override
	public void resume(Script script, Player player, Crossing crossing, int step, Point place) {
		GameObject grill = player.getWorld().getRegionManager().getRegion(place).getGameObject(place);
		trap(script, player, grill != null && grill.getID() == FAIL_GRILL ? grill : null, place, step);
	}

	/**
	 * The trap grill {@code obj} on {@code grill} from {@code from} (UndergroundPassPuzzle.java:59-76): before each step's
	 * wait the record names the next step and the grill's tile, and it is cleared with the last line.
	 */
	private static void trap(Script script, Player player, GameObject obj, Point grill, int from) {
		switch (from) {
			case 0:
				mes(script, "you step onto the metal grill");
				ResumableCrossings.reached(player, Crossing.UNDERGROUND_PASS_GRILL_TRAP, 1, grill);
				delay(script, 3);
			case 1:
				player.message("it's a trap");
				player.teleport(711, 3464);
				ResumableCrossings.reached(player, Crossing.UNDERGROUND_PASS_GRILL_TRAP, 2, grill);
				delay(script, 3);
			case 2:
				mes(script, "you fall onto a pit of spikes");
				ResumableCrossings.reached(player, Crossing.UNDERGROUND_PASS_GRILL_TRAP, 3, grill);
				delay(script, 3);
			case 3:
				player.teleport(679, 3448);
				player.damage((int) (getCurrentLevel(player, Skill.HITS.id()) * 0.2D));
				player.message("you crawl out of the pit");
				if (obj != null) {
					player.getWorld().replaceGameObject(obj,
						new GameObject(obj.getWorld(), obj.getLocation(), 778, obj.getDirection(), obj
							.getType()));
					player.getWorld().delayedSpawnObject(obj.getLoc(), (int) config(script).scaledGameMs(1000));
				}
				ResumableCrossings.reached(player, Crossing.UNDERGROUND_PASS_GRILL_TRAP, 4, grill);
				delay(script, 3);
			case 4:
				player.message("and off the metal grill");
				ResumableCrossings.crossed(player);
				break;
			default:
				throw new IllegalArgumentException("step " + from);
		}
	}

	private void moveForward(Player player, GameObject obj) {
		player.message("you step onto the metal grill");
		player.message("you tread carefully as you move forward");
		if (obj.getID() == 777) {
			player.teleport(681, 3446);
		} else if (obj.getID() == 785) {
			player.teleport(683, 3446);
		} else if (obj.getID() == 786) {
			player.teleport(683, 3448);
		} else if (obj.getID() == 787) {
			player.teleport(685, 3448);
		} else if (obj.getID() == 788) {
			player.teleport(687, 3448);
		} else if (obj.getID() == 789) {
			player.teleport(687, 3450);
		} else if (obj.getID() == 790) {
			player.teleport(687, 3452);
		} else if (obj.getID() == 791) {
			player.teleport(689, 3452);
		}
	}
}
