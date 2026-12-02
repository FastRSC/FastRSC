package fastrsc.content.plugins.authentic.quests.free;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.QuestInterface;
import fastrsc.content.plugins.shared.constants.Quest;
import fastrsc.content.plugins.shared.model.QuestReward;
import fastrsc.content.plugins.shared.model.XPReward;
import fastrsc.content.api.plugins.triggers.*;
import fastrsc.content.api.util.rsc.DataConversions;

import java.util.ArrayList;
import java.util.List;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class DemonSlayer implements QuestInterface,
	KillNpcTrigger, TalkNpcTrigger, OpLocTrigger,
	UseLocTrigger, PlayerRangeNpcTrigger, AttackNpcTrigger {

	@Override
	public int getQuestId() {
		return Quests.DEMON_SLAYER;
	}

	@Override
	public String getQuestName() {
		return "Demon slayer";
	}

	@Override
	public int getQuestPoints() {
		return Quest.DEMON_SLAYER.reward().getQuestPoints();
	}

	@Override
	public boolean isMembers() {
		return false;
	}

	@Override
	public void handleReward(Script script, Player player) {
		player.message("You have completed the demonslayer quest");
		final QuestReward reward = Quest.DEMON_SLAYER.reward();
		for (XPReward xpReward : reward.getXpRewards()) {
			incStat(player, xpReward.getSkill().id(), xpReward.getBaseXP(), xpReward.getVarXP());
		}
		incQP(player, reward.getQuestPoints(), !player.isUsingClientBeforeQP());
	}

	@Override
	public boolean blockUseLoc(Player player, GameObject obj, Item item) {
		return obj.getID() == 77;
	}

	@Override
	public void onUseLoc(Script script, Player player, GameObject obj, Item item) {
		if (obj.getID() == 77) {
			switch (player.getQuestStage(this)) {
				case 0:
				case 1:
					mes(script, "I have no reason to do that.");
					delay(script, 3);
					break;
				case 2:
				case 3:
				case 4:
				case -1:
					//even post-quest was the same thing
					if (item.getCatalogId() == ItemId.BUCKET_OF_WATER.id()) {
						mes(script, "You pour the liquid down the drain");
						delay(script, 3);
						mes(script, "Ok I think I've washed the key down into the sewer");
						delay(script, 3);
						mes(script, "I'd better go down and get it before someone else finds it");
						delay(script, 3);
						// The water may be gone by the end of the wait, a deliberate deviation (design §2, U179).
						if (player.getCarriedItems().remove(new Item(ItemId.BUCKET_OF_WATER.id())) == -1) return;
						var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.BUCKET.id()));
						player.getWorld().registerItem(
							new GroundItem(player.getWorld(), ItemId.SILVERLIGHT_KEY_3.id(), 117, 3294, 1, player));
					}
					break;
			}
		}
	}

	@Override
	public boolean blockTalkNpc(Player player, Npc n) {
		return DataConversions.inArray(new int[] { NpcId.GYPSY.id(), NpcId.SIR_PRYSIN.id(),
				NpcId.TRAIBORN_THE_WIZARD.id(), NpcId.CAPTAIN_ROVIN.id() }, n.getID());
	}

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == 77;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (obj.getID() == 77 && obj.getY() == 461) {
			switch (player.getQuestStage(this)) {
				case 0:
				case 1:
					mes(script, "I can see a key but can't quite reach it...");
					delay(script, 3);
					break;
				case 2:
				case 3:
				case 4:
					mes(script, "This is the drainpipe");
					delay(script, 3);
					mes(script, "Running from the kitchen sink to the sewer");
					delay(script, 3);
					mes(script, "I can see a key just inside the drain");
					delay(script, 3);
					mes(script, "That must be the key Sir Prysin dropped");
					delay(script, 3);
					mes(script, "I don't seem to be able to quite reach it");
					delay(script, 3);
					mes(script, "It's stuck part way down");
					delay(script, 3);
					mes(script, "I wonder if I can dislodge it somehow");
					delay(script, 3);
					mes(script, "And knock it down into the sewers");
					delay(script, 3);
					break;
				case -1:
					mes(script, "This is the drainpipe");
					delay(script, 3);
					mes(script, "Running from the kitchen sink to the sewer");
					delay(script, 3);
					mes(script, "I can see a key just inside the drain");
					delay(script, 3);
					mes(script, "I don't seem to be able to quite reach it");
					delay(script, 3);
					mes(script, "It's stuck part way down");
					delay(script, 3);
					mes(script, "I wonder if I can dislodge it somehow");
					delay(script, 3);
					mes(script, "And knock it down into the sewers");
					delay(script, 3);
					break;
			}
		}
	}

	@Override
	public void onTalkNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.GYPSY.id()) {
			gypsyDialogue(script, player, n, -1);
		} else if (n.getID() == NpcId.SIR_PRYSIN.id()) {
			sirPrysinDialogue(script, player, n, -1);
		} else if (n.getID() == NpcId.TRAIBORN_THE_WIZARD.id()) {
			traibornTheWizDialogue(script, player, n, -1);
		} else if (n.getID() == NpcId.CAPTAIN_ROVIN.id()) {
			captainRovinDialogue(script, player, n, -1);
		}
	}

	private void captainRovinDialogue(Script script, Player player, Npc n, int cID) {
		int questStage = player.getQuestStage(this);
		if (cID == -1) {
			List<String> choices = new ArrayList<>();
			npcsay(script, player, n, "What are you doing up here?",
				"Only the palace guards are allowed up here");
			choices.add("I am one of the palace guards");
			choices.add("What about the king?");

			if (questStage >= 2)
				choices.add("Yes I know but this important");

			if (config(script).WANT_CUSTOM_QUESTS
				&& getMaxLevel(player, Skill.ATTACK.id()) >= 99)
				choices.add("Attack Skillcape");

			int choice = multi(script, player, n, false, choices.toArray(new String[0])); // Do not send choice to client
			if (choice == 0) {
				say(script, player, n, "I am one of the palace guard");
				captainRovinDialogue(script, player, n, CaptainRovin.PALACE);
			} else if (choice == 1) {
				say(script, player, n, "What about the king?");
				captainRovinDialogue(script, player, n, CaptainRovin.KING);
			} else {
				if (choice != -1 && choices.get(choice).equalsIgnoreCase("Attack Skillcape")) {
					if (config(script).WANT_CUSTOM_SPRITES && getMaxLevel(player, Skill.ATTACK.id()) >= 99) {
						npcsay(script, player, n, "I see you too are a master of attack",
							"You are worthy to wield the Attack Skillcape",
							"The cost is 99,000 coins");
						int choice2 = multi(script, player, n, true, "I'll buy one", "Not at the moment");
						if (choice2 == 0) {
							if (player.getCarriedItems().getInventory().countId(ItemId.COINS.id()) >= 99000) {
								if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 99000)) > -1) {
									give(player, ItemId.ATTACK_CAPE.id(), 1);
									npcsay(script, player, n, "Congratulations",
										"Wearing this cape in battle",
										"will increase to your accuracy");
								}
							} else {
								npcsay(script, player, n, "You don't have the money?",
									"Get lost");
							}
						}
					}
				} else if (choice != -1 && choices.get(choice).equalsIgnoreCase("Yes I know but this important")) {
					// A deliberate deviation (design §2, U12): upstream looks an unanswered menu's -1 up and throws
					// (DemonSlayer.java:211); the dialogue ends there as the throw ended it.
					if (questStage > 1) {
						say(script, player, n, "Yes, I know, but this is important");
						captainRovinDialogue(script, player, n, CaptainRovin.IMPORTANT);
					}
				}
			}
		}

		switch (cID) {
			case CaptainRovin.PALACE:
				npcsay(script, player, n, "No, you're not. I know all the palace guard");
				int choice2 = multi(script, player, n, "I'm a new recruit",
					"I've had extensive plastic surgery");
				if (choice2 == 0) {
					captainRovinDialogue(script, player, n, CaptainRovin.RECRUIT);
				} else if (choice2 == 1) {
					captainRovinDialogue(script, player, n, CaptainRovin.SURGERY);
				}
				break;

			case CaptainRovin.SURGERY:
				npcsay(script, player, n, "What sort of surgery is that?", "Never heard of it",
					"Besides, you look reasonably healthy",
					"Why is this relevant anyway?",
					"You still shouldn't be here");
				break;
			case CaptainRovin.KING:
				say(script, player, n, "Surely you'd let him up here?");
				npcsay(script, player, n, "Well, yes, I suppose we'd let him up",
					"He doesn't generally want to come up here",
					"But if he did want to", "He could come up",
					"Anyway, you're not the king either",
					"So get out of my sight");
				break;
			case CaptainRovin.IMPORTANT:
				npcsay(script, player, n, "Ok, I'm listening", "Tell me what's so important");
				int choice = multi(script, player, n,
					"There's a demon who wants to invade this city",
					"Erm I forgot",
					"The castle has just received it's ale delivery");
				if (choice == 0) {
					captainRovinDialogue(script, player, n, CaptainRovin.DEMON_INVASION);
				} else if (choice == 1) {
					captainRovinDialogue(script, player, n, CaptainRovin.I_FORGOT);
				} else if (choice == 2) {
					captainRovinDialogue(script, player, n, CaptainRovin.DELIVERY);
				}
				break;
			case CaptainRovin.DEMON_INVASION:
				npcsay(script, player, n, "Is it a powerful demon?");
				say(script, player, n, "Yes, very");
				npcsay(script, player, n, "Well as good as the palace guards are",
					"I don't think they're up to taking on a very powerful demon");
				say(script, player, n,
					"No no, it's not them who's going to fight the demon",
					"It's me");
				npcsay(script, player, n, "What all by yourself?");
				say(script, player, n,
					"Well I am going to use the powerful sword silverlight",
					"Which I believe you have one of the keys for");
				npcsay(script, player, n, "Yes you're right", "Here you go");
				// The key with the line, a deliberate deviation (design §2, U216); upstream waits 3
				// (DemonSlayer.java:274).
				mes(script, "Captain Rovin hands you a key");
				give(player, ItemId.SILVERLIGHT_KEY_2.id(), 1);
				break;
			case CaptainRovin.I_FORGOT:
				npcsay(script, player, n, "Well it can't be that important then");
				say(script, player, n, "How do you know?");
				npcsay(script, player, n, "Just go away");
				break;
			case CaptainRovin.DELIVERY:
				npcsay(script, player, n, "Now that is important",
					"However, I'm the wrong person to speak to about it",
					"Go talk to the kitchen staff");
				break;
			case CaptainRovin.RECRUIT:
				npcsay(script, player, n, "I interview all the new recruits",
					"I'd know if you were one of them");
				say(script, player, n, "That blows that story out of the window then");
				npcsay(script, player, n, "Get out of my sight");
				break;
		}
	}

	private void traibornTheWizDialogue(Script script, Player player, Npc n, int cID) {

		if (cID == -1) {
			switch (player.getQuestStage(this)) {
				case -1:
				case 0:
				case 1:
					npcsay(script, player, n, "Ello young thingummywut");
					int choice = multi(script, player, n,
						"Whats a thingummywut?",
						"Teach me to be a mighty and powerful wizard");
					if (choice == 0) {
						traibornTheWizDialogue(script, player, n, Traiborn.THINGWUT);
						int choice2 = multi(script, player, n,
							"Err you just called me thingummywut",
							"Tell me what they look like and I'll mash 'em");
						if (choice2 == 0) {
							traibornTheWizDialogue(script, player, n, Traiborn.CALLEDME);
							int choice3 = multi(script, player, n,
								"Err I'd better be off really",
								"They're right, you are mad");
							if (choice3 == 0) {
								traibornTheWizDialogue(script, player, n, Traiborn.BEOFF);
							} else if (choice3 == 1) {
								traibornTheWizDialogue(script, player, n, Traiborn.MAD);
							}
						} else if (choice2 == 1) {
							traibornTheWizDialogue(script, player, n, Traiborn.MASHEM);
						}
					} else if (choice == 1) {
						traibornTheWizDialogue(script, player, n, Traiborn.TEACHME);
					}
					break;
				//stage of not having obtained silverlight and having obtained it
				case 3:
				case 4:
					//key obtained, present in inventory
					if (player.getCarriedItems().hasCatalogID(ItemId.SILVERLIGHT_KEY_1.id())) {
						npcsay(script, player, n, "Ello young thingummywut");
						int choice3 = multi(script, player, n,
							"Whats a thingummywut?",
							"Teach me to be a mighty and powerful wizard");
						if (choice3 == 0) {
							traibornTheWizDialogue(script, player, n, Traiborn.THINGWUT);
						} else if (choice3 == 1) {
							traibornTheWizDialogue(script, player, n, Traiborn.TEACHME);
						}
					}
					//cache of bone task done
					else if (player.getCache().hasKey("done_bone_task")) {
						say(script, player, n, "I've lost the key you gave me");
						npcsay(script, player, n, "Yes I know", "It was returned to me",
							"If you want it back",
							"you're going to have to collect another 25 sets of bones");
						//player needs to redo bone task
						player.getCache().remove("done_bone_task");
					} else {
						npcsay(script, player, n, "How are you doing finding bones?");
						if (player.getCarriedItems().getInventory().countId(ItemId.BONES.id()) <= 0) {
							say(script, player, n, "I haven't got any at the moment");
							npcsay(script, player, n, "Never mind. Keep working on it");
							return;
						}
						say(script, player, n, "I have some bones");
						npcsay(script, player, n, "Give 'em here then");
						int boneCount = 0;
						if (!player.getCache().hasKey("traiborn_bones"))
							player.getCache().set("traiborn_bones", boneCount);
						else
							boneCount = player.getCache().getInt("traiborn_bones");

						// Each bone's line, then 4 ticks, then the bone, a deliberate deviation (design §2, U216);
						// upstream takes the bone first and waits a tick (DemonSlayer.java:367-370). A bone gone by the
						// end of the wait ends the hand-in uncounted; each bone taken is counted in its tick.
						while (player.getCarriedItems().getInventory().countId(ItemId.BONES.id()) > 0) {
							player.message("You give Traiborn a set of bones");
							delay(script, 4);
							if (player.getCarriedItems().remove(new Item(ItemId.BONES.id())) == -1)
								break;
							boneCount++;
							player.getCache().set("traiborn_bones", boneCount);
							if (boneCount >= 25)
								break;
						}
						player.getCache().set("traiborn_bones", boneCount);
						if (boneCount >= 25) {
							npcsay(script, player, n, "Hurrah! That's all 25 sets of bones");
							mes(script, "Traiborn places the bones in a circle on the floor");
							delay(script, 3);
							mes(script, "Traiborn waves his arms about");
							delay(script, 3);
							npcsay(script, player, n, "Wings of dark and colour too",
								"Spreading in the morning dew");
							mes(script, "The wizard waves his arms some more");
							delay(script, 3);
							npcsay(script, player, n, "Locked away I have a key",
								"Return it now unto me");
							mes(script, "Traiborn smiles");
							delay(script, 3);
							// The key with the line and the wait after it, a deliberate deviation (design §2, U216);
							// upstream waits before the key (DemonSlayer.java:391-392).
							mes(script, "Traiborn hands you a key");
							var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.SILVERLIGHT_KEY_1.id(), 1));
							player.getCache().store("done_bone_task", true);
							delay(script, 3);
							say(script, player, n, "Thank you very much");
							npcsay(script, player, n,
								"Not a problem for a friend of sir what's-his-face");
							player.getCache().remove("traiborn_bones");
						} else {
							say(script, player, n, "That's all of them");
							npcsay(script, player, n, "I still need more");
							say(script, player, n, "Ok, I'll look for some more");
						}
					}
					break;
				case 2:
					npcsay(script, player, n, "Ello young thingummywut");
					int choice4;
					if (!player.getCarriedItems().hasCatalogID(ItemId.SILVERLIGHT_KEY_1.id())) {
						choice4 = multi(script, player, n,
							"Whats a thingummywut?",
							"Teach me to be a mighty and powerful wizard",
							"I need to get a key given to you by Sir Prysin");
					} else {
						choice4 = multi(script, player, n,
							"Whats a thingummywut?",
							"Teach me to be a mighty and powerful wizard");
					}
					if (choice4 == 0) {
						traibornTheWizDialogue(script, player, n, Traiborn.THINGWUT);
					} else if (choice4 == 1) {
						traibornTheWizDialogue(script, player, n, Traiborn.TEACHME);
					} else if (choice4 == 2) {
						npcsay(script, player, n, "Sir Prysin?  Who's that?",
							"What would I want his key for?");
						int choice5 = multi(script, player, n,
							"He told me you were looking after it for him",
							"He's one of the king's knights",
							"Well, have you got any keys knocking around?");
						if (choice5 == 0) {
							npcsay(script, player,
								n,
								"That wasn't very clever of him",
								"I'd lose my head if it wasn't screwed on properly",
								"Go tell him to find someone else",
								"to look after his valuables in future");
							int choice6 = multi(script, player, n,
								"Ok, I'll go and tell him that",
								"Well, have you got any keys knocking around?");
							if (choice6 == 0) {
								npcsay(script, player, n, "Oh that's great",
									"If it wouldn't be too much trouble");
								int choice7 = multi(script, player, n,
									"Err I'd better be off really",
									"Well, have you got any keys knocking around?");
								if (choice7 == 0) {
									traibornTheWizDialogue(script, player, n, Traiborn.BEOFF);
								} else if (choice7 == 1) {
									traibornTheWizDialogue(script, player, n, Traiborn.KNOCKING);
								}
							} else if (choice6 == 1) {
								traibornTheWizDialogue(script, player, n, Traiborn.KNOCKING);
							}
						} else if (choice5 == 1) {
							npcsay(script, player, n, "Say, I remember a knight with a key",
								"He had nice shoes",
								"and didn't like my homemade spinach rolls",
								"Would you like a spinach roll?");
							int choice8 = multi(script, player, n,
								"Yes Please",
								"Just tell me if you have the key");
							if (choice8 == 0) {
								// Both lines and the roll in one tick, a deliberate deviation (design §2, U216);
								// upstream waits 3 after each (DemonSlayer.java:463, :465).
								mes(script, "Traiborn digs around in the pockets of his robes");
								mes(script, "Traiborn hands you a spinach roll");
								give(player, ItemId.SPINACH_ROLL.id(), 1);
								say(script, player, n, "Thank you very much");
								int choice9 = multi(script, player, n,
									"Err I'd better be off really",
									"Well, have you got any keys knocking around?");
								if (choice9 == 0) {
									traibornTheWizDialogue(script, player, n, Traiborn.BEOFF);
								} else if (choice9 == 1) {
									traibornTheWizDialogue(script, player, n, Traiborn.KNOCKING);
								}
							} else if (choice8 == 1) {
								npcsay(script, player, n, "The key?", "The key to what?",
									"There's more than one key in the world, don't you know?",
									"Would be a bit odd if there was only one");
								int choice9a = multi(script, player, n, false, //do not send over
									"It's the key to get a sword called Silverlight",
									"You've lost it, haven't you?");
								if (choice9a == 0) {
									say(script, player, n, "Its the key to get a sword called Silverlight");
									npcsay(script, player, n, "Silverlight? Never heard of that",
										"Sounds a good name for a ship",
										"Are you sure it's not the name of a ship, rather than a sword?");
									int choice9b = multi(script, player, n,
										"Yeah, pretty sure",
										"Well, have you got any keys knocking around?");
									if (choice9b == 0) {
										npcsay(script, player, n, "That's a pity",
											"Waste of a name");
										int opts = multi(script, player, n,
											"Err I'd better be off really",
											"Well, have you got any keys knocking around?");
										if (opts == 0) {
											traibornTheWizDialogue(script, player, n, Traiborn.BEOFF);
										} else if (opts == 1) {
											traibornTheWizDialogue(script, player, n, Traiborn.KNOCKING);
										}
									} else if (choice9b == 1) {
										traibornTheWizDialogue(script, player, n, Traiborn.KNOCKING);
									}
								} else if (choice9a == 1) {
									say(script, player, n, "You've lost it, haven't you?");
									npcsay(script, player, n, "Me?  Lose things?",
										"Thats a nasty accusation");
									say(script, player, n, "Well, have you got any keys knocking around?");
									traibornTheWizDialogue(script, player, n, Traiborn.KNOCKING);
								}
							}
						} else if (choice5 == 2) {
							traibornTheWizDialogue(script, player, n, Traiborn.KNOCKING);
						}
					}
					break;
			}
		}

		switch (cID) {
			case Traiborn.TEACHME:
				npcsay(script, player, n, "Wizard, Eh?",
					"You don't want any truck with that sort",
					"They're not to be trusted",
					"That's what I've heard anyways");
				int choice4 = multi(script, player, n, false,
					"So aren't you a wizard?",
					"Oh I'd better stop talking to you then"); // Don't send to client
				if (choice4 == 0) {
					say(script, player, n, "So aren't you a wizard");
					npcsay(script, player, n, "How dare you?", "Of course I'm a wizard",
						"Now don't be so cheeky or I'll turn you into a frog");
				} else if (choice4 == 1) {
					say(script, player, n, "Oh I'd better stop talking to you then");
					npcsay(script, player, n, "Cheerio then", "Was nice chatting to you");
				}
				break;
			case Traiborn.THINGWUT:
				npcsay(script, player, n, "A thingummywut?", "Where? , Where?",
					"Those pesky thingummywuts", "They get everywhere",
					"They leave a terrible mess too");
				break;
			case Traiborn.CALLEDME:
				npcsay(script, player, n, "You're a thingummywut?",
					"I've never seen one up close before",
					"They said I was mad", "Now you are my proof",
					"There ARE thingummywuts in this tower",
					"Now where can I find a cage big enough to keep you?");
				break;
			case Traiborn.MASHEM:
				npcsay(script, player, n, "Don't be ridiculous", "No-one has ever seen one",
					"They're invisible", "Or a myth",
					"Or a figment of my imagination",
					"Can't remember which right now");
				break;
			case Traiborn.BEOFF:
				npcsay(script, player, n, "Oh ok have a good time", "and watch out for sheep!",
					"They're more cunning than they look");
				break;
			case Traiborn.MAD:
				npcsay(script, player, n, "That's a pity",
					"I thought maybe they were winding me up");
				break;
			case Traiborn.KNOCKING:
				npcsay(script, player, n, "Now you come to mention it - yes I do have a key",
					"Its in my special closet of valuable stuff",
					"Now how do I get into that?");
				mes(script, "The wizard scratches his head");
				delay(script, 3);
				npcsay(script, player, n, "I sealed it using one of my magic rituals",
					"so it would make sense that another ritual",
					"Would open it again");
				mes(script, "The wizard beams");
				delay(script, 3);
				say(script, player, n, "So do you know what ritual to use?");
				npcsay(script, player, n, "Let me think a second");
				delay(script, 2);
				npcsay(script, player, n, "Yes a simple drazier style ritual should suffice",
					"Hmm",
					"Main problem with that is I'll need 25 sets of bones",
					"Now where am I going to get hold of something like that");
				int choices = multi(script, player, n, false,
					"Hmm, that's too bad. I really need that key",
					"I'll get the bones for you");
				if (choices == 0) {
					say(script, player, n, "Hmm, thats too bad. I really need that key");
					npcsay(script, player, n, "Ah well sorry I couldn't be any more help");
				} else if (choices == 1) {
					say(script, player, n, "I'll get the bones for you");
					traibornTheWizDialogue(script, player, n, Traiborn.BONES);
				}
				break;
			case Traiborn.BONES:
				npcsay(script, player, n, "Ooh that would very good of you");
				say(script, player, n, "Ok I'll speak to you when I've got some bones");
				player.updateQuestStage(this, 3);
				break;
		}
	}

	private void sirPrysinDialogue(Script script, Player player, Npc n, int cID) {
		if (cID == -1) {
			int questStage = player.getQuestStage(this);
			int choice;
			switch (questStage) {
				case 0:
				case 1:
					npcsay(script, player, n, "Hello, who are you");
					String[] choices = new String[]{
						"I am a mighty adventurer. Who are you?",
						"I'm not sure, I was hoping you could tell me"
					};
					if (questStage > 0)
						choices = new String[]{
							"I am a mighty adventurer. Who are you?",
							"I'm not sure, I was hoping you could tell me",
							"Gypsy Aris said I should come and talk to you"
						};

					choice = multi(script, player, n, false, //do not send over
						choices);
					if (choice == 0) {
						say(script, player, n, "I am a mighty adventurer. Who are you?");
						npcsay(script, player, n, "I am Sir Prysin",
							"A bold and famous knight of the realm");
					} else if (choice == 1) {
						say(script, player, n, "I'm not sure. I was hoping you could tell me");
						npcsay(script, player, n, "Well I've never met you before");
					} else if (choice == 2 && questStage > 0) {
						say(script, player, n, "Gypsy Aris said I should come and talk to you");
						sirPrysinDialogue(script, player, n, SirPrysin.GYPSY);
					}
					break;
				case 2:
				case 3:
				case 4:
					//if silverlight is lost, player needs to regain keys
					if (!player.getCarriedItems().hasCatalogID(ItemId.SILVERLIGHT.id())) {
						npcsay(script, player, n, "So how are you doing with getting the keys?");
						if (player.getCarriedItems().hasCatalogID(ItemId.SILVERLIGHT_KEY_2.id())
							&& player.getCarriedItems().hasCatalogID(ItemId.SILVERLIGHT_KEY_1.id())
							&& player.getCarriedItems().hasCatalogID(ItemId.SILVERLIGHT_KEY_3.id())) {
							say(script, player, n, "I've got them all");
							sirPrysinDialogue(script, player, n, SirPrysin.GOT_THEM);
							return;
						} else if (!player.getCarriedItems().hasCatalogID(ItemId.SILVERLIGHT_KEY_2.id())
							&& !player.getCarriedItems().hasCatalogID(ItemId.SILVERLIGHT_KEY_1.id())
							&& !player.getCarriedItems().hasCatalogID(ItemId.SILVERLIGHT_KEY_3.id())) {
							say(script, player, n, "I've not found any of them yet");
						} else {
							say(script, player, n, "I've made a start");
						}
						if (player.getCarriedItems().hasCatalogID(ItemId.SILVERLIGHT_KEY_2.id())) {
							say(script, player, n, "I've got the key off Wizard Traiborn");
						}
						if (player.getCarriedItems().hasCatalogID(ItemId.SILVERLIGHT_KEY_1.id())) {
							say(script, player, n, "I've got the key off Captain Rovin");
						}
						if (player.getCarriedItems().hasCatalogID(ItemId.SILVERLIGHT_KEY_3.id())) {
							say(script, player, n,
								"I've got the key You dropped down the drain");
						}
						choice = multi(script, player, n, false,
							"Can you remind me where all the keys were again?",
							"I'm still looking");
						if (choice == 0) {
							say(script, player, n, "Can you remind me where all the keys were again");
							npcsay(script, player, n, "I kept one of the keys", "I gave the other two",
								"To other people for safe keeping", "One I gave to Rovin",
								"who is captain of the palace guard", "I gave the other to the wizard Traiborn");
							choice = multi(script, player, n,
								"Can you give me your key?",
								"Where can I find Captain Rovin?",
								"Where does the wizard live?");
							if (choice == 0) {
								sirPrysinDialogue(script, player, n, SirPrysin.YOUR_KEY);
							} else if (choice == 1) {
								sirPrysinDialogue(script, player, n, SirPrysin.ROVIN);
							} else if (choice == 2) {
								sirPrysinDialogue(script, player, n, SirPrysin.WIZARD);
							}
						} else if (choice == 1) {
							say(script, player, n, "I'm still looking");
							npcsay(script, player, n, "Ok, tell me when you've got them all");
						}
					} else {
						npcsay(script, player, n, "You sorted that demon yet?");
						say(script, player, n, "No, not yet");
						npcsay(script, player, n, "Well get on with it",
							"He'll be pretty powerful when he gets to full strength");
					}
					break;
				case -1:
					npcsay(script, player, n,
						"Hello. I've heard you stopped the demon well done");
					say(script, player, n, "Yes, that's right");
					npcsay(script, player, n, "A good job well done then");
					say(script, player, n, "Thank you");
					break;
			}
		}
		switch (cID) {
			case SirPrysin.GOT_THEM:
				npcsay(script, player, n, "Excellent. Now I can give you Silverlight");
				// 5 ticks after each line, then Silverlight given and the keys taken in one tick,
				// a deliberate deviation (design §2, U216); upstream waits 3 after each, the keys taken after the first
				// (DemonSlayer.java:707-715).
				mes(script, "You give all three keys to Sir Prysin");
				delay(script, 5);
				mes(script, "Sir Prysin unlocks a long thin box");
				delay(script, 5);
				mes(script, "Prysin hands you an impressive looking sword");
				// The keys may be gone by the end of the waits, a deliberate deviation (design §2, U179).
				if (!ifheld(player, ItemId.SILVERLIGHT_KEY_1.id(), 1) || !ifheld(player, ItemId.SILVERLIGHT_KEY_2.id(), 1)
					|| !ifheld(player, ItemId.SILVERLIGHT_KEY_3.id(), 1)) return;
				give(player, ItemId.SILVERLIGHT.id(), 1);
				var _ = player.getCarriedItems().remove(new Item(ItemId.SILVERLIGHT_KEY_1.id()));
				var _ = player.getCarriedItems().remove(new Item(ItemId.SILVERLIGHT_KEY_2.id()));
				var _ = player.getCarriedItems().remove(new Item(ItemId.SILVERLIGHT_KEY_3.id()));
				player.updateQuestStage(this, 4);
				break;
			case SirPrysin.GYPSY:
				npcsay(script, player, n, "Gypsy Aris?  Is she still alive?",
					"I remember her from when I was pretty young",
					"Well what do you need to talk to me about?");
				int choice = multi(script, player, n,
					"I need to find Silverlight",
					"Yes, she is still alive");
				if (choice == 0) {
				} else if (choice == 1) {
					npcsay(script, player, n,
						"I would have thought she would have died by now",
						"She was pretty old, when I was a lad",
						"Anyway, what can I do for you?");
					say(script, player, n, "I need to find Silverlight");
				} else break;
				sirPrysinDialogue(script, player, n, SirPrysin.SILVERLIGHT);
				break;
			case SirPrysin.SILVERLIGHT:
				npcsay(script, player, n, "What do you need to find that for?");
				say(script, player, n, "I need it to fight Delrith");
				npcsay(script, player, n, "Delrith?", "I thought the world was rid of him");
				choice = multi(script, player, n,
					"Well, the gypsy's crystal ball seems to think otherwise",
					"He's back and unfortunatly I've got to deal with him");
				if (choice == 0) {
					npcsay(script, player, n, "Well if the ball says so, I'd better help you");
				} else if (choice == 1) {
					npcsay(script, player, n, "You don't look up to much",
						"I suppose Silverlight may be good enough to carry you through though");
				} else break;
				npcsay(script, player, n, "The problem is getting silverlight");
				say(script, player, n, "You mean you don't have it?");
				npcsay(script, player, n, "Oh I do have it", "But it is so powerful",
					"That I have put it in a special box",
					"Which needs three different keys to open it",
					"That way, it won't fall into the wrong hands");
				choice = multi(script, player, n, "So give me the keys",
					"And why is this a problem?");
				if (choice == 0) {
					npcsay(script, player, n, "Um", "Well, It's not so easy");
				} else if (choice == 1) {
				} else break;
				sirPrysinDialogue(script, player, n, SirPrysin.PROBLEM);
				break;
			case SirPrysin.PROBLEM:
				npcsay(script, player, n,
					"I kept one of the keys", "I gave the other two",
					"To other people for safe keeping", "One I gave to Rovin",
					"who is captain of the palace guard",
					"I gave the other to the wizard Traiborn");
				player.updateQuestStage(this, 2);
				int problemMenu = multi(script, player, n,
					"Can you give me your key?",
					"Where can I find Captain Rovin?",
					"Where does the wizard live?");
				if (problemMenu == 0) {
					sirPrysinDialogue(script, player, n, SirPrysin.YOUR_KEY);
				} else if (problemMenu == 1) {
					sirPrysinDialogue(script, player, n, SirPrysin.ROVIN);
				} else if (problemMenu == 2) {
					sirPrysinDialogue(script, player, n, SirPrysin.WIZARD);
				}
				break;
			case SirPrysin.YOUR_KEY:
				npcsay(script, player, n, "Um", "Ah", "Well there's a problem there as well",
					"I managed to drop the key in the drain",
					"Just outside the palace kitchen",
					"It is just inside and I can't reach it");
				int yourKey = multi(script, player, n, false, //do not send over
					"So what does the drain lead to?",
					"Where can I find Captain Rovin?",
					"Where does the wizard live?");
				if (yourKey == 0) {
					say(script, player, n, "So what does the drain connect to?");
					sirPrysinDialogue(script, player, n, SirPrysin.DRAIN);
				} else if (yourKey == 1) {
					say(script, player, n, "Where can I find Captain Rovin?");
					sirPrysinDialogue(script, player, n, SirPrysin.ROVIN);
				} else if (yourKey == 2) {
					say(script, player, n, "Where does the wizard live?");
					sirPrysinDialogue(script, player, n, SirPrysin.WIZARD);
				}
				break;
			case SirPrysin.DRAIN:
				npcsay(script, player, n, "It is the drain",
					"For the drainpipe running from the sink in the kitchen",
					"Down to the palace sewers");
				int drainMenu = multi(script, player, n,
					"Where can I find Captain Rovin?",
					"Where does the wizard live?",
					"Well I'd better go key hunting");
				if (drainMenu == 0) {
					sirPrysinDialogue(script, player, n, SirPrysin.ROVIN);
				} else if (drainMenu == 1) {
					sirPrysinDialogue(script, player, n, SirPrysin.WIZARD);
				} else if (drainMenu == 2) {
					sirPrysinDialogue(script, player, n, SirPrysin.Stage2);
				}
				break;
			case SirPrysin.Stage2:
				npcsay(script, player, n, "Ok goodbye");
				break;
			case SirPrysin.ROVIN:
				npcsay(script, player, n,
					"Captain Rovin lives at the top of the guards quarters",
					"in the northwest wing of this palace");
				int rovinMenu = multi(script, player, n,
					"Can you give me your key", "Where does the wizard live?",
					"Well I'd better go key hunting");
				if (rovinMenu == 0) {
					sirPrysinDialogue(script, player, n, SirPrysin.YOUR_KEY);
				} else if (rovinMenu == 1) {
					sirPrysinDialogue(script, player, n, SirPrysin.WIZARD);
				} else if (rovinMenu == 2) {
					sirPrysinDialogue(script, player, n, SirPrysin.Stage2);
				}
				break;
			case SirPrysin.WIZARD:
				npcsay(script, player, n, "Wizard Traiborn?",
					"He is one of the wizards who lives in the tower",
					"On the little island just off the south coast",
					"I believe his quarters are on the first floor of the tower");
				int wizardMenu = multi(script, player, n,
					"Can you give me your key?",
					"Where can I find Captain Rovin?",
					"Well I'd better go key hunting");
				if (wizardMenu == 0) {
					sirPrysinDialogue(script, player, n, SirPrysin.YOUR_KEY);
				} else if (wizardMenu == 1) {
					sirPrysinDialogue(script, player, n, SirPrysin.ROVIN);
				} else if (wizardMenu == 2) {
					sirPrysinDialogue(script, player, n, SirPrysin.Stage2);
				}
				break;
		}
	}

	private void gypsyDialogue(Script script, Player player, Npc n, int conversationID) {
		if (conversationID == -1) {
			switch (player.getQuestStage(this)) {
				case 0:
					gypsyDialogue(script, player, n, GypsyConversation.INTRO);
					break;
				case 1:
					npcsay(script, player, n, "Greetings how goes thy quest?");
					say(script, player, n, "I'm still working on it");
					npcsay(script, player, n,
						"Well if you need any advice I'm always here young one");
					int choice = multi(script, player, n,
						"What is the magical incantation?",
						"Where can I find Silverlight?",
						"Well I'd better press on with it",
						"Stop calling me that");
					if (choice == 0) {
						gypsyDialogue(script, player, n, GypsyConversation.INCANTATION);
					} else if (choice == 1) {
						gypsyDialogue(script, player, n, GypsyConversation.SILVERLIGHT);
					} else if (choice == 2) {
						npcsay(script, player, n, "See you anon");
					} else if (choice == 4) {
						npcsay(script, player, n, "In the scheme of things you are very young");
						int choice2 = multi(script, player, n,
							"Ok but how old are you",
							"Oh if its in the scheme of things that's ok");
						if (choice2 == 0) {
							gypsyDialogue(script, player, n, GypsyConversation.HOW_OLD_TWO);
						} else if (choice2 == 1) {
							npcsay(script, player, n, "You show wisdom for one so young");
						}
					}
					break;
				case 2:
				case 3:
				case 4:
					npcsay(script, player, n, "How goes the quest?");
					if (!player.getCarriedItems().hasCatalogID(ItemId.SILVERLIGHT.id())) {
						say(script, player, n,
							"I found Sir Prysin. Unfortunately, I haven't got the sword yet");
						say(script, player, n, "He's made it complicated for me!");
						npcsay(script, player, n, "Ok, hurry, we haven't much time");
					} else {
						say(script, player, n,
							"I have the sword, now. I just need to kill the demon I think");
						npcsay(script, player, n, "Yep, that's right");
					}
					break;
				case -1:
					npcsay(script, player, n, "Greetings young one", "You're a hero now",
						"That was a good bit of demonslaying");
					int choice3 = multi(script, player, n,
						"How do you know I killed it?", "Thanks",
						"Stop calling me that");
					if (choice3 == 0) {
						npcsay(script, player, n, "You forget",
							"I'm good at knowing these things");
					} else if (choice3 == 2) {
						npcsay(script, player, n, "In the scheme of things you are very young");
						int choice2 = multi(script, player, n, false, //do not send over
							"Ok but how old are you",
							"Oh if its in the scheme of things that's ok");
						if (choice2 == 0) {
							say(script, player, n, "Ok but how old are you?");
							// goes to count the number of legs ...
							gypsyDialogue(script, player, n, GypsyConversation.HOW_OLD_TWO);
						} else if (choice2 == 1) {
							say(script, player, n, "Oh if its in the scheme of things that's ok");
							npcsay(script, player, n, "You show wisdom for one so young");
						}
					}
					break;
			}
		}
		switch (conversationID) {
			case GypsyConversation.INTRO:// Intro
				npcsay(script, player, n, "Hello, young one",
					"Cross my palm with silver and the future will be revealed to you");
				int introduceMenu = multi(script, player, n, "Ok, here you go",
					"Who are you calling young one?!",
					"No, I don't believe in that stuff");
				if (introduceMenu == 0) {
					gypsyDialogue(script, player, n, GypsyConversation.QUEST_START);
				} else if (introduceMenu == 1) {
					npcsay(script, player, n, "You have been on this world",
						"A relatively short time", "At least compared to me",
						"So do you want your fortune told or not?");
					int choice = multi(script, player, n, "Yes please",
						"No, I don't believe in that stuff",
						"Ooh how old are you then?");
					if (choice == 0) {
						gypsyDialogue(script, player, n, GypsyConversation.YES_PLEASE);
					} else if (choice == 1) {
						npcsay(script, player, n, "Ok suit yourself");
					} else if (choice == 2) {
						gypsyDialogue(script, player, n, GypsyConversation.HOW_OLD);
					}
				} else if (introduceMenu == 2) {
					npcsay(script, player, n, "Ok suit yourself");
				}
				break;
			case GypsyConversation.HOW_OLD:
				npcsay(script, player, n, "Older than you imagine");
				int choice = multi(script, player, n, false, //do not send over
					"Believe me, I have a good imagination",
					"How do you know how old I think you are?",
					"Oh pretty old then");
				if (choice == 0) {
					// Believe me, I have a good imagination
					say(script, player, n, "Believe me, I have a good imagination");
					npcsay(script, player, n, "You seem like just the sort of person",
						"Who would want their fortune told then");
					choice = multi(script, player, n, "No, I don't believe in that stuff",
						"Yes please");
					if (choice == 0) {
						// No I don't believe in that stuff
						npcsay(script, player, n, "Ok suit yourself");
					} else if (choice == 1) {
						// Yes please
						gypsyDialogue(script, player, n, GypsyConversation.YES_PLEASE);
					}
				} else if (choice == 1) {
					// How do you know how old I think you are?
					say(script, player, n, "How do you know how old I think you are");
					npcsay(script, player, n, "I have the power to know",
						"Just as I have the power to foresee the future");
					choice = multi(script, player, n, false, //do not send over
						"Ok what am I thinking now?",
						"Ok but how old are you?",
						"Go on then, what's my future?");
					if (choice == 0) {
						say(script, player, n, "Ok what am I thinking now?");
						npcsay(script, player, n, "You are thinking that I'll never guess what you are thinking");
					} else if (choice == 1) {
						say(script, player, n, "Ok but how old are you?");
						gypsyDialogue(script, player, n, GypsyConversation.HOW_OLD_TWO);
					} else if (choice == 2) {
						say(script, player, n, "Go on then what's my future");
						npcsay(script, player, n, "Cross my palm with silver and I'll tell you");
						int crosspalm = multi(script, player, n, false, //do not send over
							"Ok here you go", "Oh you want me to pay. No thanks");
						if (crosspalm == 0) {
							say(script, player, n, "Ok, here you go");
							gypsyDialogue(script, player, n, GypsyConversation.QUEST_START);
						} else if (crosspalm == 1) {
							say(script, player, n, "Oh you want me to pay. No thanks");
							npcsay(script, player, n, "Go away then");
						}
					}
				} else if (choice == 2) {
					// Oh pretty old then
					say(script, player, n, "Oh pretty old then");
					npcsay(script, player, n, "Yes I'm old", "Don't rub it in");
				}
				break;
			case GypsyConversation.HOW_OLD_TWO:
				npcsay(script, player, n,
					"Count the number of legs of the chairs in the blue moon inn",
					"And multiply that number by seven");
				say(script, player, n, "Errr yeah whatever");
				break;
			case GypsyConversation.YES_PLEASE:
				npcsay(script, player, n,
					"Cross my palm with silver then");
				int crosspalm = multi(script, player, n, false, //do not send over
					"Ok here you go", "Oh you want me to pay. No thanks");
				if (crosspalm == 0) {
					say(script, player, n, "Ok, here you go");
					gypsyDialogue(script, player, n, GypsyConversation.QUEST_START);
				} else if (crosspalm == 1) {
					say(script, player, n, "Oh you want me to pay. No thanks");
					npcsay(script, player, n, "Go away then");
				}
				break;
			case GypsyConversation.QUEST_START:// Quest Start
				if (player.getCarriedItems().hasCatalogID(ItemId.COINS.id())) {
					var _ = player.getCarriedItems().remove(new Item(ItemId.COINS.id()));
				}
				else {
					say(script, player, n, "Oh dear. I don't have any money");
					break;
				}
				npcsay(script, player, n, "Come closer",
					"And listen carefully to what the future holds for you",
					"As I peer into the swirling mists of the crystal ball",
					"I can see images forming", "I can see you",
					"You are holding a very impressive looking sword",
					"I'm sure I recognise that sword",
					"There is a big dark shadow appearing now", "Aaargh");
				int aargh = multi(script, player, n,
					"Very interesting what does the Aaargh bit mean?",
					"Are you alright?", "Aaargh?");
				if (aargh > -1) {
					npcsay(script, player, n, "Aaargh its Delrith", "Delrith is coming");
					choice = multi(script, player, n, "Who's Delrith?",
						"Get a grip!");
					if (choice == 0) {
						gypsyDialogue(script, player, n, GypsyConversation.WHO_IS_DELRITH);
					} else if (choice == 1) {
						npcsay(script, player, n, "Sorry. I didn't expect to see Delrith",
							"I had to break away quickly in case he detected me");
						say(script, player, n, "Who's Delrith?");
						gypsyDialogue(script, player, n, GypsyConversation.WHO_IS_DELRITH);
					}
					player.updateQuestStage(this, 1);
				}
				break;

			case GypsyConversation.WHO_IS_DELRITH:
				npcsay(script, player,
					n,
					"Delrith",
					"Delrtih is a powerfull demon",
					"Oh I really hope he didn't see me",
					"Looking at him through my crystal ball",
					"He tried to destroy this city 150 years ago",
					"He was stopped just in time, by the great hero Wally",
					"Wally managed to trap the demon",
					"In the stone circle just south of this city",
					"Using his magic sword silverlight",
					"Ye Gods",
					"Silverlight was the sword you were holding in the ball vision",
					"You are the one destined to try and stop the demon this time");
				choice = multi(script, player, n, false, //do not send over
					"How am I meant to fight a demon who can destroy cities?",
					"Ok where is he? I'll kill him for you",
					"Wally doesn't sound like a very heroic name");
				if (choice == 0) {
					say(script, player, n, "How am I meant to fight a demon who can destroy cities");
					npcsay(script, player, n, "I admit it won't be easy");
					gypsyDialogue(script, player, n, GypsyConversation.DEFEATING_DELRITH);
				} else if (choice == 1) {
					say(script, player, n, "Ok where is he? I'll kill him for you");
					npcsay(script, player, n, "Well you can't just go and fight",
						"He can't be harmed by ordinary weapons");
					gypsyDialogue(script, player, n, GypsyConversation.DEFEATING_DELRITH);
				} else if (choice == 2) {
					say(script, player, n, "Wally doesn't sound a very heroic name");
					gypsyDialogue(script, player, n, GypsyConversation.WALLY);
				}
				break;
			case GypsyConversation.DEFEATING_DELRITH:
				npcsay(script, player,
					n,
					"Wally managed to arrive at the stone circle",
					"Just as Delrith was summoned by a cult of chaos druids",
					"By reciting the correct magical incantation",
					"and thrusting Silverlight into Delrith, while he was newly summoned",
					"Wally was able to imprison Delrith",
					"in the stone block in the centre of the circle",
					"Delrith will come forth from the stone circle again",
					"I would imagine an evil sorcerer is already starting on the rituals",
					"To summon Delrith as we speak");
				gypsyDialogue(script, player, n, GypsyConversation.INCANTATION_SILVERLIGHT_MENU);
				break;

			case GypsyConversation.INCANTATION:
				npcsay(script, player, n, "Oh yes let me think a second");
				mes(script, "The gypsy is thinking");
				// 15 ticks of thought, a deliberate deviation (design §2, U216); upstream waits 3
				// (DemonSlayer.java:1114).
				delay(script, 15);
				npcsay(script, player, n, "Alright I've got it now I think", "It goes",
					"Carlem", "Aber", "Camerinthum", "Purchai", "Gabindo",
					"Have you got that?");
				say(script, player, n, "I think so, yes");
				choice = multi(script, player, n,
					"Ok thanks. I'll do my best to stop the Demon",
					"Where can I find Silverlight?");
				if (choice == 0) {
					gypsyDialogue(script, player, n, GypsyConversation.ILL_DO_MY_BEST);
				} else if (choice == 1) {
					gypsyDialogue(script, player, n, GypsyConversation.SILVERLIGHT);
				}
				break;

			case GypsyConversation.INCANTATION_SILVERLIGHT_MENU:
				choice = multi(script, player, n,
					"What is the magical incantation?",
					"Where can I find Silverlight?");
				if (choice == 0) {
					npcsay(script, player, n, "Oh yes let me think a second");
					mes(script, "The gypsy is thinking");
					// 15 ticks of thought, a deliberate deviation (design §2, U216); upstream waits 3
					// (DemonSlayer.java:1136).
					delay(script, 15);
					npcsay(script, player, n, "Alright I've got it now I think", "It goes",
						"Carlem", "Aber", "Camerinthum", "Purchai", "Gabindo",
						"Have you got that?");
					say(script, player, n, "I think so, yes");
					choice = multi(script, player, n,
						"Ok thanks. I'll do my best to stop the Demon",
						"Where can I find Silverlight?");
					if (choice == 0) {
						gypsyDialogue(script, player, n, GypsyConversation.ILL_DO_MY_BEST);
					} else if (choice == 1) {
						gypsyDialogue(script, player, n, GypsyConversation.SILVERLIGHT);
					}
				} else if (choice == 1) {
					npcsay(script, player,
						n,
						"Silverlight has been passed down through Wally's descendents",
						"I believe it is currently in the care of one of the king's knights",
						"called Sir Prysin",
						"He shouldn't be to hard to find he lives in the royal palace in this city",
						"Tell him Gypsy Aris sent you");
					choice = multi(script, player, n,
						"Ok thanks. I'll do my best to stop the Demon",
						"What is the magical incantation?");
					if (choice == 0) {
						gypsyDialogue(script, player, n, GypsyConversation.ILL_DO_MY_BEST);
					} else if (choice == 1) {
						gypsyDialogue(script, player, n, GypsyConversation.INCANTATION);
					}
				}
				break;

			case GypsyConversation.WALLY:
				npcsay(script, player,
					n,
					"Yes I know. Maybe that is why history doesn't remember him",
					"However he was a very great hero.",
					"Who knows how much pain and suffering",
					"Delrith would have brought forth without Wally to stop him",
					"It looks like you are going to need to perform similar heroics");
				choice = multi(script, player, n,
					"How am I meant to fight a demon who can destroy cities?",
					"Ok where is he? I'll kill him for you");
				if (choice == 0) {
					npcsay(script, player, n, "I admit it won't be easy");
					gypsyDialogue(script, player, n, GypsyConversation.DEFEATING_DELRITH);
				} else if (choice == 1) {
					npcsay(script, player, n, "Well you can't just go and fight",
						"He can't be harmed by ordinary weapons");
					gypsyDialogue(script, player, n, GypsyConversation.DEFEATING_DELRITH);
				}
				break;

			case GypsyConversation.SILVERLIGHT:
				npcsay(script, player,
					n,
					"Silverlight has been passed down through Wally's descendents",
					"I believe it is currently in the care of one of the king's knights",
					"called Sir Prysin",
					"He shouldn't be to hard to find he lives in the royal palace in this city",
					"Tell him Gypsy Aris sent you");
				choice = multi(script, player, n,
					"Ok thanks. I'll do my best to stop the Demon",
					"What is the magical incantation?");
				if (choice == 0) {
					gypsyDialogue(script, player, n, GypsyConversation.ILL_DO_MY_BEST);
				} else if (choice == 1) {
					gypsyDialogue(script, player, n, GypsyConversation.INCANTATION);
				}
				break;
			case GypsyConversation.ILL_DO_MY_BEST:
				npcsay(script, player, n, "Good luck, may Guthix be with you");
				break;
		}
	}

	@Override
	public void onAttackNpc(Script script, Player player, Npc affectedmob) {
		if (affectedmob.getID() == NpcId.DELRITH.id()) {
			switch (player.getQuestStage(this)) {
				case 0:
				case 1:
				case 2:
				case 3:
					say(script, player, null, "I'd rather not. He looks scary");
				case 4:
					if (!player.getCarriedItems().getEquipment().hasEquipped(ItemId.SILVERLIGHT.id())) {
						say(script, player, null, "Maybe I'd better wield silverlight first");
					} else {
						// silverlight effect shared in its own file
						affectedmob.getSkills().setLevel(Skill.HITS.id(), affectedmob.getDef().getHits());
						player.resetMenuHandler();
						player.setOption(-1);
					}
					break;
				case -1:
					player.message("You've already done that quest");
			}
		}
	}

	@Override
	public boolean blockAttackNpc(Player player, Npc n) {
		if (n.getID() == NpcId.DELRITH.id()) {
			switch (player.getQuestStage(this)) {
				case 0:
				case 1:
				case 2:
				case 3:
					return true;
				case 4:
					if (!player.getCarriedItems().getEquipment().hasEquipped(ItemId.SILVERLIGHT.id())) {
						return true;
					}
					break;
				case -1:
					return true;
			}
		}
		return false;
	}

	public void onKillNpc(Script script, Player player, Npc npc) {
		npc.getSkills().setLevel(Skill.HITS.id(), npc.getDef().getHits());

		if (player.getMenuHandler() == null
			&& player.getCarriedItems().getEquipment().hasEquipped(ItemId.SILVERLIGHT.id())
			&& player.inCombat()) {

			mes(script, "As you strike Delrith a vortex opens up");
			delay(script, 3);
			if (!player.inCombat()) {
				npc.killed = false;
				return;
			}
			say(script, player, npc, "Now what was that incantation again");
			int choice = multi(script, player, npc,
				"Carlem Gabindo Purchai Zaree Camerinthum",
				"Purchai Zaree Gabindo Carlem Camerinthum",
				"Purchai Camerinthum Aber Gabindo Carlem",
				"Carlem Aber Camerinthum Purchai Gabindo");
			if (choice == -1) {
				npc.killed = false;
			} else if (choice == 3) {
				mes(script, "Delrith is sucked back into the dark dimension from which he came");
				delay(script, 2);
				npc.remove();
				if (player.getQuestStage(Quests.DEMON_SLAYER) != -1) {
					//remove flags in case they are present with drop trick
					player.getCache().remove("done_bone_task");
					player.getCache().remove("traiborn_bones");
					player.sendQuestComplete(script, getQuestId());
				}
				return;
			} else {
				// 3 ticks after each line, a deliberate deviation (design §2, U216); upstream waits 2, 2 and none
				// (DemonSlayer.java:1291-1296).
				mes(script, "As you chant, Delrith is sucked towards the vortex");
				delay(script, 3);
				mes(script, "Suddenly the vortex closes");
				delay(script, 3);
				player.message("And Delrith is still here");
				delay(script, 3);
				player.message("That was the wrong incantation");
			}
		}
		npc.killed = false;
	}

	@Override
	public boolean blockKillNpc(Player player, Npc n) {
		return n.getID() == NpcId.DELRITH.id();
	}

	@Override
	public boolean blockPlayerRangeNpc(Player player, Npc n) {
		return n.getID() == NpcId.DELRITH.id();
	}

	@Override
	public void onPlayerRangeNpc(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.DELRITH.id()) {
			player.message("You cannot attack Delrith without the silverlight sword");
		}
	}

	class GypsyConversation {
		static final int INTRO = 0;
		static final int YES_PLEASE = 1;
		static final int QUEST_START = 2;
		static final int DEFEATING_DELRITH = 3;
		static final int WHO_IS_DELRITH = 4;
		static final int WALLY = 5;
		static final int INCANTATION_SILVERLIGHT_MENU = 6;
		static final int SILVERLIGHT = 7;
		static final int ILL_DO_MY_BEST = 8;
		static final int INCANTATION = 9;
		static final int HOW_OLD = 10;
		static final int HOW_OLD_TWO = 11;
	}

	class SirPrysin {
		static final int GOT_THEM = 9;
		static final int ALIVE = 8;
		static final int DRAIN = 7;
		static final int PROBLEM = 6;
		static final int WIZARD = 5;
		static final int ROVIN = 4;
		static final int YOUR_KEY = 3;
		static final int Stage2 = 2;
		static final int SILVERLIGHT = 1;
		static final int GYPSY = 0;
	}

	class Traiborn {
		static final int TEACHME = 0;
		static final int THINGWUT = 1;
		static final int CALLEDME = 2;
		static final int MASHEM = 3;
		static final int BEOFF = 4;
		static final int MAD = 5;
		static final int KNOCKING = 6;
		static final int BONES = 7;
	}

	class CaptainRovin {
		static final int PALACE = 7;
		static final int RECRUIT = 0;
		static final int DELIVERY = 1;
		static final int I_FORGOT = 2;
		static final int DEMON_INVASION = 3;
		static final int IMPORTANT = 4;
		static final int KING = 5;
		static final int SURGERY = 6;
	}
}

