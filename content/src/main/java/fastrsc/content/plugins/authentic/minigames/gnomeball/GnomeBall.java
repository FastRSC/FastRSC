package fastrsc.content.plugins.authentic.minigames.gnomeball;

import fastrsc.content.api.constants.IronmanMode;
import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Minigames;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.event.rsc.impl.projectile.BallProjectileEvent;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.MiniGameInterface;
import fastrsc.content.plugins.authentic.minigames.gnomeball.GnomeField.Zone;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.plugins.triggers.TakeObjTrigger;
import fastrsc.content.api.plugins.triggers.UsePlayerTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;
import fastrsc.content.runtime.Detached;

public class GnomeBall implements MiniGameInterface, UsePlayerTrigger, TakeObjTrigger,
	OpInvTrigger, OpLocTrigger {

	private static final int[][] SCORES_XP = {{20, 30, 35, 40, 220} , {40, 50, 60, 70, 220}};

	@Override
	public int getMiniGameId() {
		return Minigames.GNOME_BALL;
	}

	@Override
	public String getMiniGameName() {
		return "Gnome Ball (members)";
	}

	@Override
	public boolean isMembers() {
		return true;
	}

	@Override
	public void handleReward(Script script, Player player) {
		//mini-game complete handled already
	}

	@Override
	public void onUsePlayer(Script script, Player player, Player otherPlayer, Item item) {
		if (item.getCatalogId() == ItemId.GNOME_BALL.id()) {
			if (otherPlayer.isIronMan(IronmanMode.Ironman.id()) || otherPlayer.isIronMan(IronmanMode.Ultimate.id())
				|| otherPlayer.isIronMan(IronmanMode.Hardcore.id()) || otherPlayer.isIronMan(IronmanMode.Transfer.id())) {
				player.message(otherPlayer.getUsername() + " is an Ironman. " + (otherPlayer.isMale() ? "He" : "She") + " stands alone.");
			} else {
				// does not matter where the players are at, neither in the field or wild,
				// nor if they have free inventory space
				player.getWorld().getServer().getGameEventHandler().add(new BallProjectileEvent(player.getWorld(), player, otherPlayer, 3) {
					@Override
					public void doSpell() {
						if (otherPlayer.isPlayer()) {
							// The catcher may have left the world before the ball lands, a deliberate deviation (design §2, U180).
							if (otherPlayer.isRemoved()) return;
							// The ball may be gone by the time it lands, a deliberate deviation (design §2, U179).
							if (player.getCarriedItems().remove(item) == -1) return;
							player.message("you throw the ball");

							// only the shops interface is reset is closed if they are accessing it
							if (otherPlayer.accessingShop()) {
								otherPlayer.resetShop();
							}

							var _ = otherPlayer.getCarriedItems().getInventory().add(item);
							otherPlayer.message("Warning! " + player.getUsername() + " is shooting at you!");
							otherPlayer.message("you catch the ball");
							Detached.say(player, "good catch");
						}
					}
				});
			}
		}
	}

	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		Zone playerZone = GnomeField.getInstance().resolvePositionToZone(player);
		if (playerZone == Zone.ZONE_NO_PASS) {
			player.message("you can't make the pass from here");
		} else if (playerZone == Zone.ZONE_PASS) {
			Npc gnome_team;
			if (player.getY() <= 449) {
				gnome_team = ifnearvisnpc(script, player, GnomeNpcs.GNOME_BALLER_NORTH, 10);
			}
			else {
				gnome_team = ifnearvisnpc(script, player, GnomeNpcs.GNOME_BALLER_SOUTH, 10);
			}
			if (gnome_team != null) {
				GnomeNpcs.passToTeam(script, player, gnome_team);
			}
		} else if (playerZone == Zone.ZONE_1XP_OUTER || playerZone == Zone.ZONE_1XP_INNER) {
			player.setAttribute("throwing_ball_game", true);
			Npc goalie = ifnearvisnpc(script, player, GnomeNpcs.GOALIE, 15);
			player.getWorld().getServer().getGameEventHandler().add(new BallProjectileEvent(player.getWorld(), player, goalie, 3) {
				@Override
				public void doSpell() {

				}
			});

			//logic to try to score from 1xp
			thinkbubble(script, new Item(ItemId.GNOME_BALL.id()));
			mes(script, "you throw the ball at the goal");
			delay(script, 3);
			// The ball may be gone by the end of the throw, a deliberate deviation (design §2, U182).
			if (player.getCarriedItems().remove(new Item(ItemId.GNOME_BALL.id())) == -1) return;
			int random = DataConversions.random(script, 0, 4);
			if (random < 2 + (playerZone == Zone.ZONE_1XP_INNER ? 2 : 0)) {
				mes(script, "it flys through the net...");
				delay(script, 3);
				mes(script, "into the hands of the goal catcher");
				delay(script, 3);
				Npc cheerleader = ifnearvisnpc(script, player, GnomeNpcs.CHEERLEADER, 10);
				if (cheerleader != null) {
					cheerLeaderCelebrate(script, player, cheerleader);
				}
				handleScore(player, 0);
			} else {
				if (DataConversions.random(script, 0, 2) < 2 || playerZone == Zone.ZONE_1XP_OUTER) {
					mes(script, "the ball flys way over the net");
					delay(script, 3);
				} else {
					mes(script, "the ball just misses the net");
					delay(script, 3);
				}
			}
		} else if (playerZone == Zone.ZONE_2XP_OUTER || playerZone == Zone.ZONE_2XP_INNER) {
			player.setAttribute("throwing_ball_game", true);
			Npc goalie = ifnearvisnpc(script, player, GnomeNpcs.GOALIE, 15);
			player.getWorld().getServer().getGameEventHandler().add(new BallProjectileEvent(player.getWorld(), player, goalie, 3) {
				@Override
				public void doSpell() {

				}
			});

			//logic to try to score from 2xp
			thinkbubble(script, new Item(ItemId.GNOME_BALL.id()));
			mes(script, "you throw the ball at the goal");
			delay(script, 3);
			// The ball may be gone by the end of the throw, a deliberate deviation (design §2, U182).
			if (player.getCarriedItems().remove(new Item(ItemId.GNOME_BALL.id())) == -1) return;
			int random = DataConversions.random(script, 0, 9);
			if (random < 4 + (playerZone == Zone.ZONE_2XP_INNER ? 2 : 0)) {
				mes(script, "it flys through the net...");
				delay(script, 3);
				mes(script, "into the hands of the goal catcher");
				delay(script, 3);
				Npc cheerleader = ifnearvisnpc(script, player, GnomeNpcs.CHEERLEADER, 10);
				if (cheerleader != null) {
					cheerLeaderCelebrate(script, player, cheerleader);
				}
				handleScore(player, 1);
			} else {
				if (DataConversions.random(script, 0, 2) < 2 || playerZone == Zone.ZONE_2XP_OUTER) {
					mes(script, "you miss by a mile!");
					delay(script, 3);
				} else {
					mes(script, "the ball flys way over the net");
					delay(script, 3);
				}
			}
		} else if (playerZone == Zone.ZONE_NOT_VISIBLE || playerZone == Zone.ZONE_OUTSIDE_THROWABLE) {
			thinkbubble(script, new Item(ItemId.GNOME_BALL.id()));
			mes(script, "you throw the ball at the goal");
			delay(script, 3);
			mes(script, "you miss by a mile!");
			delay(script, 3);
			mes(script, "maybe you should try playing on the pitch!");
			delay(script, 3);
		}
	}

	private void cheerLeaderCelebrate(Script script, Player player, Npc n) {

		switch(DataConversions.random(script, 0, 2)) {
		case 0:
			npcsay(script, player, n, "yeah", "good goal");
			break;
		case 1:
			npcsay(script, player, n, "yahoo", "go go traveller");
			break;
		case 2:
			npcsay(script, player, n, "yeah baby", "gimme a g, gimme an o, gimme an a, gimme an l");
			break;
		}
	}

	private void loadIfNotMemory(Player player, String cacheName) {
		//load from player cache if not present in memory
		if((player.getAttribute(cacheName, -1) == -1) && player.getCache().hasKey(cacheName)) {
			player.setAttribute(cacheName, player.getCache().getInt(cacheName));
		} else if (player.getAttribute(cacheName, -1) == -1) {
			player.setAttribute(cacheName, 0);
		}
	}

	private void handleScore(Player player, int score_zone) {
		int totalXp = 0, totalGoals = 1;

		if (player.getCache().hasKey("gnomeball_total_goals")) {
			totalGoals += player.getCache().getInt("gnomeball_total_goals");
		}

		if (player.getCache().hasKey("gnomeball_xp")) {
			totalXp += player.getCache().getInt("gnomeball_xp");
		}

		loadIfNotMemory(player, "gnomeball_goals");
		int prev_goalCount = player.getAttribute("gnomeball_goals", 0);
		player.incExp(Skill.RANGED.id(), SCORES_XP[score_zone][prev_goalCount], true);
		player.incExp(Skill.AGILITY.id(), SCORES_XP[score_zone][prev_goalCount], true);
		totalXp += SCORES_XP[score_zone][prev_goalCount];
		showScoreWindow(player, prev_goalCount+1);
		if (prev_goalCount+1 == 5) {
			ActionSender.sendTeleBubble(player, player.getX(), player.getY(), true);
		}
		player.setAttribute("gnomeball_goals", (prev_goalCount+1)%5);
		player.getCache().set("gnomeball_xp", totalXp);
		player.getCache().set("gnomeball_total_goals", totalGoals);
	}

	private void showScoreWindow(Player player, int goalNum) {
		String text = "@yel@goal";
		if (goalNum > 1) {
			text += (" " + goalNum);
		}
		if (goalNum == 5) {
			text += ("% %Well Done% %@red@Agility Bonus");
		}
		ActionSender.sendBox(player, text, false);
	}

	@Override
	public void onTakeObj(Script script, Player player, GroundItem item) {
		if (item.getID() == ItemId.GNOME_BALL.id()) {
			if (player.getCarriedItems().hasCatalogID(ItemId.GNOME_BALL.id(), Optional.of(false))) {
				mes(script, "you can only carry one ball at a time");
				delay(script, 2);
				mes(script, "otherwise it would be too easy");
				delay(script, 2);
			} else {
				player.getWorld().unregisterItem(item);
				give(player, ItemId.GNOME_BALL.id(), 1);
			}
		}
	}

	@Override
	public boolean blockUsePlayer(Player player, Player otherPlayer, Item item) {
		return item.getCatalogId() == ItemId.GNOME_BALL.id();
	}

	@Override
	public boolean blockTakeObj(Player player, GroundItem item) {
		return item.getID() == ItemId.GNOME_BALL.id();
	}

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		return item.getCatalogId() == ItemId.GNOME_BALL.id();
	}

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == 702;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (obj.getID() == 702) {
			if (player.getY() > 456 || !player.getCarriedItems().hasCatalogID(ItemId.GNOME_BALL.id(), Optional.of(false))) {
				player.message("you open the gate");
				player.message("and walk through");
				doGate(script, player, obj, 357);
			}
			else {
				player.message("you have to leave the ball here");
			}
		}
	}
}
