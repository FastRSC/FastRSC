package fastrsc.content.plugins.custom.minigames;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.CarriedItems;
import fastrsc.content.api.model.container.Inventory;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;
import fastrsc.content.api.plugins.triggers.UseInvTrigger;

import static fastrsc.content.api.plugins.Functions.getCurrentLevel;
import static fastrsc.content.api.plugins.Functions.give;
import static fastrsc.content.api.plugins.RuneScript.*;
import fastrsc.content.runtime.Script;

public class DwarfRescue implements TalkNpcTrigger, OpInvTrigger {
	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		if (item.getCatalogId() == ItemId.DWARF_SMITHY_NOTE.id()) {
			mes(script, "the note reads....");
			ActionSender.sendBox(player, "How to obtain the Dragon Scale Mail% %"
				+ "Required Items:% %"
				+ "500 Dragon Metal Chains% "
				+ "150 Chipped Dragon Scales% %"
				+ "Dragon metal chains can be smithed(req 90) from dragon metal bars (one bar -> 50 chains)% "
				+ "Speak to the dwarven smithy for details to obtain dragon bars% %"
				+ "Chipped dragon scales are crafted(req 90, chisel) from King Black Dragon scales% %"
				+ "One all items are prepared, seek out Wayne in Falador", true);
		}
	}

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		return item.getCatalogId() == ItemId.DWARF_SMITHY_NOTE.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc npc) {
		if (npc.getID() == NpcId.GRAMAT.id()) {
			int stage = player.getCache().hasKey("miniquest_dwarf_youth_rescue") ? player.getCache().getInt("miniquest_dwarf_youth_rescue") : -1;
			switch (stage) {
				case -1:
					npcsay(script, "what is a dwarf to do", "my son has ignored my warnings", "now he is in danger");
					if (player.getQuestStage(Quests.DWARF_CANNON) == -1) {
						npcsay(script,  ".." + player.getUsername() + "!",
							"maybe you could help us again",
							"my son has wandered into our new construction zone",
							"could you see to his safe return");
						say(script, "where should I look for him");
						npcsay(script, "just inside the mines there is a ladder",
							"he's somewhere down there");
						player.getCache().set("miniquest_dwarf_youth_rescue", 0);
					}
					break;
				case 0:
					npcsay(script, "please hurry", "my son is in danger");
					break;
				case 1:
					npcsay(script, "my son told me how you helped him",
						"i'm eternally grateful",
						"he said you have his teddy");
					if (ifheld(script, ItemId.TEDDY.id(), 1)) {
						say(script, "i do, and i fixed it");
						mes(script, "You hand over the teddy");
						delay(script, 3);
						// The teddy may be gone by the end of the hand-over, a deliberate deviation (design §2, U179).
						if (!ifheld(script, ItemId.TEDDY.id(), 1)) return;
						player.getCache().set("miniquest_dwarf_youth_rescue", 2);
						remove(script, ItemId.TEDDY.id(), 1);
						npcsay(script, "yet again you've proven a friend to us",
							"i will talk to our best smithy",
							"he works at the new lava forge deep underground",
							"as our ally you will have access to its power",
							"please take this and read it");
						mes(script, "Gramat hands you a note");
						give(player, ItemId.DWARF_SMITHY_NOTE.id(), 1);
						delay(script, 3);
						npcsay(script, "if you follow the steps on the note",
							"you will be rewarded in combat");
						mes(script, "You have completed the dwarf youth rescue miniquest!");
					} else {
						say(script, "i do, but it's damaged",
							"let me repair it first");
						npcsay(script, "he loves that teddy",
							"and i love him",
							"sew it with some needle and thread",
							"then return to me");
					}
					break;
				case 2:
					npcsay(script, "thank you for rescuing my son",
						"you are a hero among us dwarves");
					break;
			}
		} else if (npc.getID() == NpcId.DWARVEN_SMITHY.id()) {
			int stage = player.getCache().hasKey("miniquest_dwarf_youth_rescue") ? player.getCache().getInt("miniquest_dwarf_youth_rescue") : -1;
			if (stage == 2) {
				npcsay(script, "oi " + player.getUsername(),
					"Gramat told me about you",
					"this forge is yours to use",
					"it's hot enough to melt the strongest of metals",
					"dragon long swords smelt to one bar",
					"dragon axes smelt to two");
			} else
				npcsay(script, "this is our reason for digging",
					"it's the latest in dwarven technology",
					"this furnace uses the intense heat of lava",
					"our enemies will suffer from its forgings");
		} else if (npc.getID() == NpcId.DWARVEN_YOUTH.id()) {
			int stage = player.getCache().hasKey("miniquest_dwarf_youth_rescue") ? player.getCache().getInt("miniquest_dwarf_youth_rescue") : -1;
			if (stage < 1) {
				if (ifheld(script, ItemId.TEDDY_HEAD.id(), 1)
					&& ifheld(script, ItemId.TEDDY_BOTTOM.id(), 1)) {
					npcsay(script, "have you found teddy?");
					say(script, "well.. yes?");
					npcsay(script, "teddy! i'm so happy!",
						"let me see him!");
					say(script, "it's too dangerous here",
						"let's go back first");
					npcsay(script, "ok. i have extra runes",
						"please give teddy to my father");
					player.teleport(271, 3339, true);
					say(script, "i'd better repair this",
						"i bet i could sew it",
						"with a needle and some thread");
					player.getCache().set("miniquest_dwarf_youth_rescue",1);
				} else {
					npcsay(script, "please help me",
						"i want to return to father",
						"but I've lost my teddy",
						"i can't leave him behind");
				}
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc npc) {
		return npc.getID() == NpcId.GRAMAT.id() || npc.getID() == NpcId.DWARVEN_SMITHY.id() || npc.getID() == NpcId.DWARVEN_YOUTH.id();
	}
}
