package fastrsc.content.plugins.authentic.quests.members.digsite;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.triggers.UseNpcTrigger;
import fastrsc.content.api.plugins.triggers.TalkNpcTrigger;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class DigsiteWorkman implements TalkNpcTrigger, UseNpcTrigger {

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return n.getID() == NpcId.WORKMAN.id() || n.getID() == NpcId.WORKMAN_UNDERGROUND.id();
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.WORKMAN.id()) {
			switch (player.getQuestStage(Quests.DIGSITE)) {
				case -1:
					say(script, player, n, "Hello there");
					npcsay(script, player, n, "Ah it's the great archaeologist!",
						"Congratulations on your discovery");
					break;
				case 0:
				case 1:
				case 2:
				case 3:
				case 4:
				case 5:
				case 6:
					say(script, player, n, "Hello there");
					npcsay(script, player, n, "Good day, what can I do for you ?");
					int menu = multi(script, player, n,
						"What do you do here ?",
						"I'm not sure...",
						"Can I dig around here ?");
					if (menu == 0) {
						npcsay(script, player, n, "I am involved in various stages of the dig",
							"From the initial investigation to the installation of the mine shafts");
						say(script, player, n, "Oh okay, thanks");
					} else if (menu == 1) {
						npcsay(script, player, n, "Well, let me know when you are");
					} else if (menu == 2) {
						npcsay(script, player, n, "You can only use the site you have the appropriate exam level for");
						int sub_menu = multi(script, player, n,
							"Appropriate exam level ?",
							"I am already skilled in digging");
						if (sub_menu == 0) {
							npcsay(script, player, n, "Yes, only persons with the correct certificate of earth sciences can dig here",
								"A level 1 certificate will let you dig in a level 1 site and so on...");
							say(script, player, n, "Oh, okay I understand");
						} else if (sub_menu == 1) {
							npcsay(script, player, n, "Well that's nice for you...",
								"You can't dig around here without a certificate though");
						}
					}
					break;
			}
		}
		else if (n.getID() == NpcId.WORKMAN_UNDERGROUND.id()) {
			say(script, player, n, "Hello");
			npcsay(script, player, n, "Well well...",
				"I have a visitor",
				"What are you doing here ?");
			int menu = multi(script, player, n,
				"I have been invited to research here",
				"I am not sure really",
				"I'm here to get rich rich rich!");
			if (menu == 0) {
				npcsay(script, player, n, "Indeed you must be someone special to be allowed down here...");
				int opt1 = multi(script, player, n,
					"Do you know where to find a specimen jar ?",
					"Do you know where to find a chest key");
				if (opt1 == 0) {
					npcsay(script, player, n, "Hmmm, let me think...",
						"Nope, can't help you there i'm afraid");
				} else if (opt1 == 1) {
					npcsay(script, player, n, "Yes I might have one...");
					int opt2 = multi(script, player, n,
						"I don't suppose I could use it ?",
						"Can I buy it from you ?",
						"Hey that's my key!");
					if (opt2 == 0) {
						npcsay(script, player, n, "Aww, but I need it...");
						int opt3 = multi(script, player, n,
							"Please",
							"Can I buy it from you ?",
							"Hey that's my key!");
						if (opt3 == 0) {
							npcsay(script, player, n, "I am not sure about this...");
							int opt4 = multi(script, player, n,
								"Aww...go on",
								"Can I buy it from you ?",
								"Hey that's my key!");
							if (opt4 == 0) {
								npcsay(script, player, n, "Hmmm...well I don't know");
								int opt5 = multi(script, player, n,
									"Pretty please!",
									"Can I buy it from you ?",
									"Hey that's my key!");
								if (opt5 == 0) {
									npcsay(script, player, n, "You are trying to change my mind");
									say(script, player, n, "Of course!");
									int opt6 = multi(script, player, n,
										"Pretty please with sugar on top!",
										"Can I buy it from you ?",
										"Hey that's my key!");
									if (opt6 == 0) {
										give(player, ItemId.DIGSITE_CHEST_KEY.id(), 1);
										npcsay(script, player, n, "All right, all right!",
											"Stop begging I can't stand it.",
											"Here's the key...take care of it");
										say(script, player, n, "Thanks");
									} else if (opt6 == 1) {
										canIBuyIt(script, player, n);
									} else if (opt6 == 2) {
										myKey(script, player, n);
									}
								} else if (opt5 == 1) {
									canIBuyIt(script, player, n);
								} else if (opt5 == 2) {
									myKey(script, player, n);
								}
							} else if (opt4 == 1) {
								canIBuyIt(script, player, n);
							} else if (opt4 == 2) {
								myKey(script, player, n);
							}
						} else if (opt3 == 1) {
							canIBuyIt(script, player, n);
						} else if (opt3 == 2) {
							myKey(script, player, n);
						}
					} else if (opt2 == 1) {
						canIBuyIt(script, player, n);
					} else if (opt2 == 2) {
						myKey(script, player, n);
					}
				}
			} else if (menu == 1) {
				npcsay(script, player, n, "A miner without a clue - how funny");
			} else if (menu == 2) {
				npcsay(script, player, n, "Oh, well don't forget that wealth and riches isn't everything...");
			}
		}
	}

	private void canIBuyIt(Script script, Player player, Npc n) {
		npcsay(script, player, n, "Ooo no, I need it!");
	}

	private void myKey(Script script, Player player, Npc n) {
		npcsay(script, player, n, "You don't think im going to fall for that do you ?",
			"Get lost!");
	}

	@Override
	public boolean blockUseNpc(Player player, Npc n, Item item) {
		return n.getID() == NpcId.WORKMAN.id() && item.getCatalogId() == ItemId.DIGSITE_SCROLL.id();
	}

	@Override
	public void onUseNpc(Script script, Player player, Npc n, Item item) {
		if (n.getID() == NpcId.WORKMAN.id() && item.getCatalogId() == ItemId.DIGSITE_SCROLL.id()) {
			say(script, player, n, "Here, have a look at this...");
			npcsay(script, player, n, "I give permission...blah de blah etc....",
				"Okay that's all in order, you may use the mineshafts now",
				"I'll hang onto this scroll shall I ?");
			say(script, player, n, "Thanks");
			// The scroll may be gone by the end of the talk, a deliberate deviation (design §2, U182).
			if (player.getCarriedItems().remove(new Item(ItemId.DIGSITE_SCROLL.id())) == -1) return;
			if (!player.getCache().hasKey("digsite_winshaft") && player.getQuestStage(Quests.DIGSITE) == 5) {
				player.getCache().store("digsite_winshaft", true);
			}
		}
	}
}
