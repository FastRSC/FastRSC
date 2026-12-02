package fastrsc.content.plugins.authentic.quests.members.legendsquest.obstacles;

import fastrsc.content.api.external.SpellDef;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.net.rsc.handlers.SpellHandler;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.plugins.triggers.SpellLocTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class LegendsQuestDarkMetalGate implements OpLocTrigger, SpellLocTrigger {


	public static final int DARK_METAL_GATE = 1165;

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == DARK_METAL_GATE;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (obj.getID() == DARK_METAL_GATE) {
			if (command.equalsIgnoreCase("open")) {
				if (player.getY() <= 3715) {
					mes(script, "You open the gates and walk through..");
					delay(script, 2);
					player.teleport(474, 3720);
					player.message("You magically appear in another area of the cave system.");
					return;
				}
				mes(script, "This gate is fused with rock, it doesn't seem possible to open it.");
				delay(script, 2);
				mes(script, "But it does look slightly strange in some way.");
				delay(script, 2);
			} else if (command.equalsIgnoreCase("search")) {
				mes(script, "It just looks like a normal gate...");
				delay(script, 5);
				mes(script, "At first...");
				delay(script);
				mes(script, "And then you notice that some of the bars of metal make up letters.");
				delay(script, 2);
				mes(script, "After some time you manage to make sense of it...");
				delay(script, 2);
				mes(script, "Would you like to read it?");
				delay(script, 2);
				int menu = multi(script, player,
					"Yes, I'll read it.",
					"No, I don't want to read that.",
					"Search further...");
				if (menu == 0) {
					mes(script, "You attempt to read the message in the gate...");
					delay(script, 2);
					ActionSender.sendBox(player, "Gates of metal will not be kind, % %To those who care not for the way of mind. % %To all men of learning and supernatural powers, % %With book and rune spend the long dark hours. % %If passage further you would endure, % %Give me a taste of your power so pure. % %", true);
				} else if (menu == 1) {
					player.message("You decide not to read the message.");
				} else if (menu == 2) {
					mes(script, "You scour the gate for any more clues...");
					delay(script, 2);
					mes(script, "Something etched into the wall nearby catches your eye...");
					delay(script, 2);
					mes(script, "It looks like a picture of four pillars or constructions.");
					delay(script, 2);
					mes(script, "Over the first pillar is a picture of a cloud...");
					delay(script, 2);
					mes(script, "Over the second pillar are some etched flickering flames...");
					delay(script, 2);
					mes(script, "Over the third pillar is the carved image of a dew drop or a tear...");
					delay(script, 2);
					mes(script, "Over the fourth pillar is the likeness of a ploughed field...");
					delay(script, 2);
					mes(script, "All of these images are contained within a sphere.");
					delay(script, 2);
					say(script, player, null, "Hmmm, I wonder what they could mean?");
				}
			}
		}
	}

	@Override
	public void onSpellLoc(Script script, Player player, GameObject obj, SpellDef spell) {
		if (obj.getID() == DARK_METAL_GATE) {
			switch (spell.getName()) {
				case "Charge Fire Orb":
				case "Charge air Orb":
				case "Charge Water Orb":
				case "Charge earth Orb":
					if (!SpellHandler.checkAndRemoveRunes(player, spell)) {
						return;
					}
					mes(script, "The orb shatters with the power of the magic.");
					delay(script, 2);
					mes(script, "The spell works and the gates open.");
					delay(script, 2);
					player.teleport(474, 3714);
					mes(script, "You magically appear in a different part of the cave system.");
					delay(script, 8);
					mes(script, "It seems that the gate was a test of magical ability.");
					delay(script, 2);
					mes(script, "As soon as you enter this room, you are filled with dread.");
					delay(script, 2);
					mes(script, "In the centre of the room is a large gaping hole.");
					delay(script, 2);
					mes(script, "It goes down a long way...");
					delay(script, 2);
					break;
				default:
					player.message("Nothing interesting happens");
					break;
			}
		}
	}

	@Override
	public boolean blockSpellLoc(Player player, GameObject obj, SpellDef spell) {
		return obj.getID() == DARK_METAL_GATE;
	}
}
