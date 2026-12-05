package fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpBoundTrigger;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.plugins.triggers.UseLocTrigger;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class UndergroundPassDungeonFloor implements OpLocTrigger, OpBoundTrigger, UseLocTrigger {

	/**
	 * OBJECT IDs
	 **/
	public static int SPIDER_NEST_RAILING = 171;
	public static int LADDER = 920;
	public static int TOMB_OF_IBAN = 878;
	public static int DWARF_BARREL = 880;
	public static int PILE_OF_MUD = 890;

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == LADDER || obj.getID() == TOMB_OF_IBAN || obj.getID() == DWARF_BARREL || obj.getID() == PILE_OF_MUD;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (obj.getID() == LADDER) {
			mes(script, "you climb the ladder");
			delay(script, 3);
			player.message("it leads to some stairs, you walk up...");
			player.teleport(782, 3549);
		}
		else if (obj.getID() == TOMB_OF_IBAN) {
			mes(script, "you try to open the door of the tomb");
			delay(script, 3);
			player.message("but the door refuses to open");
			mes(script, "you hear a noise from below");
			delay(script, 3);
			player.message("@red@leave me be");
			GameObject claws_of_iban = new GameObject(player.getWorld(), Point.location(player.getX(), player.getY()), 879, 0, 0);
			addloc(claws_of_iban);
			player.damage(((int) getCurrentLevel(player, Skill.HITS.id()) / 5) + 5);
			say(script, player, null, "aaarrgghhh");
			delay(script, 2);
			delloc(claws_of_iban);
		}
		else if (obj.getID() == DWARF_BARREL) {
			if (!player.getCarriedItems().hasCatalogID(ItemId.BUCKET.id(), Optional.of(false))) {
				player.message("you need a bucket first");
			} else {
				player.message("you poor some of the strong brew into your bucket");
				var _ = player.getCarriedItems().remove(new Item(ItemId.BUCKET.id()));
				var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.DWARF_BREW.id()));
			}
		}
		else if (obj.getID() == PILE_OF_MUD) {
			mes(script, "you climb the pile of mud");
			delay(script, 3);
			player.message("it leads to an old stair way");
			player.teleport(773, 3417);
		}
	}

	@Override
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		return obj.getID() == TOMB_OF_IBAN && (item.getCatalogId() == ItemId.DWARF_BREW.id() || item.getCatalogId() == ItemId.TINDERBOX.id());
	}

	@Override
	public void onUseLoc(Script script, Player player, GameObject obj, Item item) {
		if (obj.getID() == TOMB_OF_IBAN && item.getCatalogId() == ItemId.DWARF_BREW.id()) {
			if (player.getCache().hasKey("doll_of_iban") && player.getQuestStage(Quests.UNDERGROUND_PASS) == 6) {
				player.message("you pour the strong alcohol over the tomb");
				if (!player.getCache().hasKey("brew_on_tomb") && !player.getCache().hasKey("ash_on_doll")) {
					player.getCache().store("brew_on_tomb", true);
				}
				// The trigger's item is still carried at the plugin's first run (design §2, U178).
				var _ = player.getCarriedItems().remove(new Item(ItemId.DWARF_BREW.id()));
				var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.BUCKET.id()));
			} else {
				mes(script, "you consider pouring the brew over the grave");
				delay(script, 3);
				player.message("but it seems such a waste");
			}
		}
		else if (obj.getID() == TOMB_OF_IBAN && item.getCatalogId() == ItemId.TINDERBOX.id()) {
			mes(script, "you try to set alight to the tomb");
			delay(script, 3);
			if (player.getCache().hasKey("brew_on_tomb") && !player.getCache().hasKey("ash_on_doll")) {
				mes(script, "it bursts into flames");
				delay(script, 3);
				changeloc(obj, new GameObject(obj.getWorld(), obj.getLocation(), 97, obj.getDirection(), obj
					.getType()));
				addloc(obj.getWorld(), obj.getLoc(), (int) config(script).scaledGameMs(10000));
				mes(script, "you search through the remains");
				delay(script, 3);
				if (!player.getCarriedItems().hasCatalogID(ItemId.IBANS_ASHES.id(), Optional.of(false))) {
					player.message("and find the ashes of ibans corpse");
					addobject(ItemId.IBANS_ASHES.id(), 1, 726, 654, player);
				} else {
					player.message("but find nothing");
				}
				player.getCache().remove("brew_on_tomb");
			} else {
				player.message("but it will not light");
			}
		}
	}

	@Override
	public boolean blockOpBound(Player player, GameObject obj, Integer click) {
		return obj.getID() == SPIDER_NEST_RAILING;
	}

	@Override
	public void onOpBound(Script script, Player player, GameObject obj, Integer click) {
		if (obj.getID() == SPIDER_NEST_RAILING) {
			mes(script, "you search the bars");
			delay(script, 3);
			if (player.getCache().hasKey("doll_of_iban") || player.getQuestStage(Quests.UNDERGROUND_PASS) >= 7 || player.getQuestStage(Quests.UNDERGROUND_PASS) == -1) {
				mes(script, "there's a gap big enough to squeeze through");
				delay(script, 3);
				player.message("would you like to try");
				int menu = multi(script, player,
					"nope",
					"yes, lets do it");
				if (menu == 1) {
					player.message("you squeeze through the old railings");
					if (obj.getDirection() == 0) {
						if (obj.getY() == player.getY())
							player.teleport(obj.getX(), obj.getY() - 1);
						else
							player.teleport(obj.getX(), obj.getY());
					}
				}
			} else {
				player.message("but you can't quite squeeze through");
			}
		}
	}
}
