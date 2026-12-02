package fastrsc.content.plugins.authentic.quests.members.grandtree;

import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.content.ResumableCrossings;
import fastrsc.content.api.content.ResumableCrossings.Crossing;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.util.rsc.DataConversions;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class GnomeGlider implements TalkNpcTrigger, OpLocTrigger, ResumableCrossings.Resumer {

	@Override
	public boolean blockOpLoc(Player n, GameObject obj, String command) {
		return obj.getID() == 618;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		mes(script, "only the gnomes can fly these");
	}

	@Override
	public Crossing[] crossings() {
		return new Crossing[] {Crossing.GLIDER_TO_KARAMJA, Crossing.GLIDER_TO_VARROCK, Crossing.GLIDER_TO_AL_KHARID,
			Crossing.GLIDER_TO_WHITE_WOLF_MOUNTAIN, Crossing.GLIDER_CRASH_IN_KARAMJA, Crossing.GLIDER_TO_STRONGHOLD};
	}

	/**
	 * A flight run on from a step a save caught it at, a deliberate deviation (design §2, D-resumable-crossings). The Grand
	 * Tree's pilot the player's lines after the take-off are said to is the world's one (GnomeGlider.java:91), found again,
	 * and said to no one should it be gone; the crash's pilot and jogre are found again as the flight finds them.
	 */
	@Override
	public void resume(Script script, Player player, Crossing crossing, int step, Point place) {
		Npc pilot = crossing == Crossing.GLIDER_TO_STRONGHOLD ? null
			: player.getWorld().getNpcById(NpcId.GNOME_PILOT_GRANDTREE.id());
		if (crossing == Crossing.GLIDER_CRASH_IN_KARAMJA) {
			crash(script, player, pilot, step);
		} else {
			flight(script, player, pilot, crossing, step);
		}
	}

	/**
	 * A flight from its take-off from {@code from}, to where {@code crossing} lands, then "ouch" but back at the Stronghold
	 * (GnomeGlider.java:57-59, :88-91): before the take-off's wait the record names the landing, and it is cleared as the
	 * player lands.
	 */
	private static void flight(Script script, Player player, Npc n, Crossing crossing, int from) {
		switch (from) {
			case 0:
				player.teleport(221, 3567);
				ResumableCrossings.reached(player, crossing, 1);
				say(script, player, n, "whhaaaaaaaaaagghhh");
			case 1:
				switch (crossing) {
					case GLIDER_TO_KARAMJA -> player.teleport(389, 753);
					case GLIDER_TO_VARROCK -> player.teleport(58, 504);
					case GLIDER_TO_AL_KHARID -> player.teleport(88, 664);
					case GLIDER_TO_WHITE_WOLF_MOUNTAIN -> player.teleport(400, 461);
					case GLIDER_TO_STRONGHOLD -> player.teleport(414, 2995);
					default -> throw new IllegalArgumentException(crossing.name());
				}
				ResumableCrossings.crossed(player);
				if (crossing != Crossing.GLIDER_TO_STRONGHOLD) {
					say(script, player, n, "ouch");
				}
				break;
			default:
				throw new IllegalArgumentException("step " + from);
		}
	}

	/**
	 * The Grand Tree quest's flight that crashes in south Karamja from {@code from} (GnomeGlider.java:158-178), each call
	 * that says lines a step: before its waits the record names the next step, and it is cleared as the jogre gives chase.
	 * The pilot and the jogre, found within 5 and 15 tiles, are found again the same way for a step after the one that
	 * found them; one not found skips its lines, as there.
	 */
	private static void crash(Script script, Player player, Npc n, int from) {
		Npc pilot = from >= 3 && from <= 7 ? ifnearvisnpc(script, player, NpcId.GNOME_PILOT_KARAMJA_BROKEN.id(), 5) : null;
		Npc jogre = from == 9 ? ifnearvisnpc(script, player, NpcId.JOGRE.id(), 15) : null;
		switch (from) {
			case 0:
				player.teleport(221, 3567);
				ResumableCrossings.reached(player, Crossing.GLIDER_CRASH_IN_KARAMJA, 1);
				say(script, player, n, "whhaaaaaaaaaagghhh");
			case 1:
				player.teleport(425, 764);
				ResumableCrossings.reached(player, Crossing.GLIDER_CRASH_IN_KARAMJA, 2);
				say(script, player, n, "ouch");
			case 2:
				pilot = ifnearvisnpc(script, player, NpcId.GNOME_PILOT_KARAMJA_BROKEN.id(), 5);
				if (pilot != null) {
					ResumableCrossings.reached(player, Crossing.GLIDER_CRASH_IN_KARAMJA, 3);
					npcsay(script, player, pilot, "ouch");
				}
			case 3:
				if (pilot != null) {
					player.message("you crash in south karamja");
					ResumableCrossings.reached(player, Crossing.GLIDER_CRASH_IN_KARAMJA, 4);
					npcsay(script, player, pilot, "sorry about that, are you ok");
				}
			case 4:
				if (pilot != null) {
					ResumableCrossings.reached(player, Crossing.GLIDER_CRASH_IN_KARAMJA, 5);
					say(script, player, pilot, "i seem to be fine, can't say the same for your glider");
				}
			case 5:
				if (pilot != null) {
					ResumableCrossings.reached(player, Crossing.GLIDER_CRASH_IN_KARAMJA, 6);
					npcsay(script, player, pilot, "i don't think i can fix this",
						"looks like we'll be heading back by foot",
						"i hope you find what you came for adventurer");
				}
			case 6:
				if (pilot != null) {
					ResumableCrossings.reached(player, Crossing.GLIDER_CRASH_IN_KARAMJA, 7);
					say(script, player, pilot, "me too, take care little man");
				}
			case 7:
				if (pilot != null) {
					ResumableCrossings.reached(player, Crossing.GLIDER_CRASH_IN_KARAMJA, 8);
					npcsay(script, player, pilot, "traveller watch out");
				}
			case 8:
				jogre = ifnearvisnpc(script, player, NpcId.JOGRE.id(), 15);
				if (jogre != null) {
					ResumableCrossings.reached(player, Crossing.GLIDER_CRASH_IN_KARAMJA, 9);
					npcsay(script, player, jogre, "grrrrr");
				}
			case 9:
				if (jogre != null) {
					jogre.setChasing(player);
				}
				ResumableCrossings.crossed(player);
				break;
			default:
				throw new IllegalArgumentException("step " + from);
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return DataConversions.inArray(new int[] {NpcId.GNOME_PILOT_GRANDTREE.id(), NpcId.GNOME_PILOT_KARAMJA_BROKEN.id(),
				NpcId.GNOME_PILOT_KARAMJA.id(), NpcId.GNOME_PILOT_VARROCK.id(), NpcId.GNOME_PILOT_ALKHARID.id(), NpcId.GNOME_PILOT_WHITEMOUNTAIN.id()}, n.getID());
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.GNOME_PILOT_VARROCK.id()) {
			say(script, player, n, "hello again");
			npcsay(script, player, n, "well hello adventurer",
				"as you can see we crashed on impact",
				"i don't think it'll fly again",
				"sorry but you'll have to walk");
		}
		else if (n.getID() == NpcId.GNOME_PILOT_KARAMJA.id() || n.getID() == NpcId.GNOME_PILOT_ALKHARID.id() || n.getID() == NpcId.GNOME_PILOT_WHITEMOUNTAIN.id()) {
			if (player.getQuestStage(Quests.GRAND_TREE) == -1) {
				say(script, player, n, "hello again");
				npcsay(script, player, n, "well hello adventurer");
				npcsay(script, player, n, "would you like to go to the tree gnome stronghold?");
				int travelBackMenu = multi(script, player, n,
					"ok then",
					"no thanks");
				if (travelBackMenu == 0) {
					npcsay(script, player, n, "ok, hold on tight");
					mes(script, "you both hold onto the wooden beam");
					delay(script, 3);
					mes(script, "you take a few steps backand rush forwards");
					delay(script, 3);
					mes(script, "the glider just lifts of the ground");
					delay(script, 3);
					flight(script, player, n, Crossing.GLIDER_TO_STRONGHOLD, 0);
				}
				return;
			}
			say(script, player, n, "hello");
			npcsay(script, player, n, "hello traveller");
		}
		else if (n.getID() == NpcId.GNOME_PILOT_GRANDTREE.id()) {
			say(script, player, n, "hello");
			if (player.getQuestStage(Quests.GRAND_TREE) == -1) {
				npcsay(script, player, n, "well hello again traveller");
				npcsay(script, player, n, "can i take you somewhere?");
				npcsay(script, player, n, "i can fly like the birds");
				int menu = multi(script, player, n, false, //do not send over
					"karamja",
					"varrock",
					"Al kharid",
					"white wolf mountain",
					"I'll stay here thanks");
				if (menu == 0) {
					say(script, player, n, "take me to karamja");
					npcsay(script, player, n, "ok, your the boss, jump on",
						"hold on tight, it'll be a rough ride");
					mes(script, "you hold on tight to the glider's wooden beam");
					delay(script, 3);
					mes(script, "the pilot leans back and then pushes the glider forward");
					delay(script, 3);
					mes(script, "you float softly off the grand tree");
					delay(script, 3);
					flight(script, player, n, Crossing.GLIDER_TO_KARAMJA, 0);
				} else if (menu == 1) {
					say(script, player, n, "take me to Varrock");
					npcsay(script, player, n, "ok, your the boss, jump on",
						"hold on tight, it'll be a rough ride");
					mes(script, "you hold on tight to the glider's wooden beam");
					delay(script, 3);
					mes(script, "the pilot leans back and then pushes the glider forward");
					delay(script, 3);
					mes(script, "you float softly off the grand tree");
					delay(script, 3);
					flight(script, player, n, Crossing.GLIDER_TO_VARROCK, 0);
				} else if (menu == 2) {
					say(script, player, n, "take me to Al kharid");
					npcsay(script, player, n, "ok, your the boss, jump on",
						"hold on tight, it'll be a rough ride");
					mes(script, "you hold on tight to the glider's wooden beam");
					delay(script, 3);
					mes(script, "the pilot leans back and then pushes the glider forward");
					delay(script, 3);
					mes(script, "you float softly off the grand tree");
					delay(script, 3);
					flight(script, player, n, Crossing.GLIDER_TO_AL_KHARID, 0);
				} else if (menu == 3) {
					say(script, player, n, "take me to White wolf mountain");
					npcsay(script, player, n, "ok, your the boss, jump on",
						"hold on tight, it'll be a rough ride");
					mes(script, "you hold on tight to the glider's wooden beam");
					delay(script, 3);
					mes(script, "the pilot leans back and then pushes the glider forward");
					delay(script, 3);
					mes(script, "you float softly off the grand tree");
					delay(script, 3);
					flight(script, player, n, Crossing.GLIDER_TO_WHITE_WOLF_MOUNTAIN, 0);
				} else if (menu == 4) {
					say(script, player, n, "i'll stay here thanks");
					npcsay(script, player, n, "no worries, let me know if you change your mind");
				}
				return;
			} else if (player.getQuestStage(Quests.GRAND_TREE) >= 8 && player.getQuestStage(Quests.GRAND_TREE) <= 9) {
				npcsay(script, player, n, "hi, the king said that you need to leave");
				say(script, player, n, "yes, apparently humans are invading");
				npcsay(script, player, n, "i find that hard to believe",
					"i have lots of human friends");
				say(script, player, n, "it seems a bit strange to me");
				npcsay(script, player, n, "well, would you like me to take you somewhere?");
				int menu = multi(script, player, n,
					"actually yes, take me to karamja",
					"no thanks i'm going to hang around");
				if (menu == 0) {
					npcsay(script, player, n, "ok, your the boss, jump on",
						"hold on tight, it'll be a rough ride");
					mes(script, "you hold on tight to the glider's wooden beam");
					delay(script, 3);
					mes(script, "the pilot leans back and then pushes the glider forward");
					delay(script, 3);
					mes(script, "you float softly off the grand tree");
					delay(script, 3);
					crash(script, player, n, 0);
				} else if (menu == 1) {
					npcsay(script, player, n, "ok, i'll be here if you need me");
				}
				return;
			}
			npcsay(script, player, n, "hello traveller");
		}
		else if (n.getID() == NpcId.GNOME_PILOT_KARAMJA_BROKEN.id()) {
			player.message("The Gnome pilot does not appear interested in talking");
		}
	}
}
