package fastrsc.content.plugins.authentic.quests.members;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.GroundItem;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.plugins.QuestInterface;
import fastrsc.content.plugins.custom.minigames.ALumbridgeCarol;
import fastrsc.content.plugins.shared.constants.Quest;
import fastrsc.content.plugins.shared.model.QuestReward;
import fastrsc.content.plugins.shared.model.XPReward;
import fastrsc.content.api.plugins.triggers.*;
import fastrsc.content.api.util.rsc.DataConversions;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public class GertrudesCat implements QuestInterface, TalkNpcTrigger,
	OpBoundTrigger,
	TakeObjTrigger,
	UseObjTrigger,
	UseInvTrigger,
	OpLocTrigger,
	DropObjTrigger {

	@Override
	public int getQuestId() {
		return Quests.GERTRUDES_CAT;
	}

	@Override
	public String getQuestName() {
		return "Gertrude's Cat (members)";
	}

	@Override
	public int getQuestPoints() {
		return Quest.GERTRUDES_CAT.reward().getQuestPoints();
	}

	@Override
	public boolean isMembers() {
		return true;
	}

	@Override
	public void handleReward(Script script, final Player player) {
		final QuestReward reward = Quest.GERTRUDES_CAT.reward();
		for (XPReward xpReward : reward.getXpRewards()) {
			incStat(player, xpReward.getSkill().id(), xpReward.getBaseXP(), xpReward.getVarXP());
		}
		incQP(player, reward.getQuestPoints(), !player.isUsingClientBeforeQP());
		player.message("well done, you have completed gertrudes cat quest");
	}

	@Override
	public boolean blockTalkNpc(final Player player, final Npc n) {
		return DataConversions.inArray(new int[] {NpcId.GERTRUDE.id(), NpcId.SHILOP.id(), NpcId.WILOUGH.id(),
				NpcId.KANEL.id(), NpcId.PHILOP.id()}, n.getID());
	}

	@Override
	public void onTalkNpc(Script script, final Player player, final Npc n) {
		if (!player.getWorld().getServer().getConfig().MEMBER_WORLD) {
			freePlayerDialogue(script, player, n);
			return;
		}
		if (n.getID() == NpcId.KANEL.id() || n.getID() == NpcId.PHILOP.id()) {
			player.message("The boy's busy playing");
		}
		else if (n.getID() == NpcId.GERTRUDE.id()) {
			switch (player.getQuestStage(this)) {
				case 0:
					say(script, player, n, "hello, are you ok?");
					npcsay(script, player, n, "do i look ok?...those kids drive me crazy",
						"...i'm sorry,  it's just, ive lost her");
					say(script, player, n, "lost who?");
					npcsay(script, player, n, "fluffs, poor fluffs, she never hurt anyone");
					say(script, player, n, "who's fluffs");
					npcsay(script, player, n, "my beloved feline friend fluffs",
						"she's been purring by my side for almost a decade",
						"please, could you go search for her...",
						"...while i look over the kids?");
					int first = multi(script, player, n, "well, i suppose i could",
						"what's in it for me?",
						"sorry, i'm too busy to play pet rescue");
					if (first == 0) {
						npcsay(script, player,
							n,
							"really?, thank you so much",
							"i really have no idea where she could be",
							"i think my sons, shilop and Wilough, saw the cat last",
							"they'll be out in the market place");
						say(script, player, n, "alright then, i'll see what i can do");
						player.updateQuestStage(getQuestId(), 1);
					} else if (first == 1) {
						npcsay(script, player, n,
							"i'm sorry, i'm too poor to pay you anything",
							"the best i could offer is a warm meal",
							"so, can you help?");
						int second = multi(script, player, n, "well, i suppose i could",
							"sorry, i'm too busy to play pet rescue");
						if (second == 0) {
							npcsay(script, player,
								n,
								"really?, thank you so much",
								"i really have no idea where she could be",
								"i think my sons, shilop and Wilough, saw the cat last",
								"they'll be out in the market place");
							say(script, player, n, "alright then, i'll see what i can do");
							player.updateQuestStage(getQuestId(), 1);
						} else if (second == 1) {
							npcsay(script, player, n,
								" well, ok then, i'll have to find someone else");
						}
					} else if (first == 2) {
						npcsay(script, player, n,
							" well, ok then, i'll have to find someone else");
					}
					break;
				case 1:
					say(script, player, n, "hello gertrude");
					npcsay(script, player, n, "have you seen my poor fluffs?");
					say(script, player, n, "i'm afraid not");
					npcsay(script, player, n, "what about shilop?");
					say(script, player, n, "no sign of him either");
					npcsay(script, player, n, "hmmm...strange, he should be at the market");
					break;
				case 2:
					if (!player.getCache().hasKey("cat_milk") && !player.getCache().hasKey("cat_sardine")) {
						say(script, player, n, "hello gertrude");
						npcsay(script, player, n, "hello again, did you manage to find shilop?",
							"i can't keep an eye on him for the life of me");
						say(script, player, n, "he does seem quite a handfull");
						npcsay(script, player, n, "you have no idea!.... did he help at all?");
						say(script, player, n, "i think so, i'm just going to look now");
						npcsay(script, player, n, "thanks again adventurer");
					} else if (player.getCache().hasKey("cat_milk") && !player.getCache().hasKey("cat_sardine")) {
						say(script, player, n, "hello again");
						npcsay(script, player, n, "hello, how's it going?, any luck?");
						say(script, player, n, "yes, i've found fluffs");
						npcsay(script, player, n, "well well, you are clever, did you bring her back?");
						say(script, player, n, "well, that's the thing, she refuses to leave");
						npcsay(script, player, n, "oh dear, oh dear, maybe she's just hungry",
							"she loves doogle sardines but i'm all out");
						say(script, player, n, "doogle sardines?");
						npcsay(script, player, n, "yes, raw sardines seasoned with doogle leaves",
							"unfortunatly i've used all my doogle leaves",
							"but you may find some in the woods out back");
					} else if (player.getCache().hasKey("cat_sardine")) {
						say(script, player, n, "hi");
						npcsay(script, player, n, "hey traveller, did fluffs eat the sardines?");
						say(script, player, n, "yeah, she loved them, but she still won't leave");
						npcsay(script, player, n, "well that is strange, there must be a reason!");
					}
					break;
				case 3:
					say(script, player, n, "hello gertrude",
						"fluffs ran off with her two kittens");
					npcsay(script, player, n, "you're back , thank you, thank you",
						"fluffs just came back, i think she was just upset...",
						"...as she couldn't find her kittens");
					mes(script, "gertrude gives you a hug");
					delay(script, 3);
					npcsay(script, player, n,
						"if you hadn't found her kittens they'd have died out there");
					say(script, player, n, "that's ok, i like to do my bit");
					npcsay(script, player,
						n,
						"i don't know how to thank you",
						"I have no real material possessions..but i do have kittens",
						"..i can only really look after one");
					say(script, player, n, "well, if it needs a home");
					npcsay(script, player,
						n,
						"i would sell it to my cousin in west ardounge..",
						"i hear there's a rat epidemic there..but it's too far",
						"here you go, look after her and thank you again");
					mes(script, "gertrude gives you a kitten...");
					delay(script, 3);
					mes(script, "...and some food");
					delay(script, 3);
					give(player, ItemId.KITTEN.id(), 1);
					give(player, ItemId.CHOCOLATE_CAKE.id(), 1);
					give(player, ItemId.STEW.id(), 1);
					player.sendQuestComplete(script, Quests.GERTRUDES_CAT);
					break;
				case -1:
					say(script, player, n, "hello again gertrude");
					npcsay(script, player, n, "well hello adventurer, how are you?");
					if (player.getCarriedItems().hasCatalogID(ItemId.KITTEN.id(), Optional.empty()) || player.getBank().hasItemId(ItemId.KITTEN.id())) {
						say(script, player, n, "pretty good thanks, yourself?");
						npcsay(script, player, n,
							"same old, running after shilob most of the time");
						say(script, player, n,
							"never mind, i'm sure he'll calm down with age");
					} else {
						say(script, player, n, "i'm ok, but i lost my kitten");
						npcsay(script, player, n,
							"that is a shame..as it goes fluffs just had more",
							"i'm selling them at 100 coins each...",
							"...it was shilop's idea");
						say(script, player, n, "!");
						npcsay(script, player, n, "would you like one");
						int menu = multi(script, player, n, "yes please",
							"no thanks, i've paid that boy enough already");
						if (menu == 0) {
							npcsay(script, player, n, "ok then, here you go");
							if (player.getCarriedItems().getInventory().countId(ItemId.COINS.id()) >= 100) {
								say(script, player, n, "thanks");
								mes(script, "gertrude gives you another kitten");
								delay(script, 3);
								// The coins may be gone by the end of the talk, a deliberate deviation (design §2, U179).
								if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 100)) == -1) return;
								var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.KITTEN.id()));
							} else {
								say(script, player, n,
									"oops, looks like i'm a bit short",
									"i'll have to come back later");
							}
						} else if (menu == 1) {
							// NOTHING
						}
					}
					break;
			}
		}
		//shilop & wilough same dialogue
		else if (n.getID() == NpcId.SHILOP.id() || n.getID() == NpcId.WILOUGH.id()) {
			if (config(script).A_LUMBRIDGE_CAROL && n.getID() == NpcId.SHILOP.id()) {
				if (ALumbridgeCarol.inPartyRoom(n)) {
					ALumbridgeCarol.partyDialogue(script, player, n);
					return;
				}
				int stage = ALumbridgeCarol.getStage(player);
				if (stage >= ALumbridgeCarol.FIND_SHILOP && stage <= ALumbridgeCarol.GET_SWORD) {
					ALumbridgeCarol.shilopDialogue(script, player, n, stage);
					return;
				}
			}
			switch (player.getQuestStage(this)) {
				case 0:
					say(script, player, n, "hello youngster");
					npcsay(script, player, n, "i don't talk to strange old people");
					break;
				case 1:
					say(script, player, n, "hello there, i've been looking for you");
					npcsay(script, player, n, "i didn't mean to take it!, i just forgot to pay");
					say(script, player, n,
						"what?...i'm trying to help your mum find fluffs");
					npcsay(script, player, n,
						"ohh..., well, in that case i might be able to help",
						"fluffs followed me to my secret play area..",
						"i haven't seen him since"); // NOTE: misgendered fluffs; she's usually referred to as female.
					say(script, player, n, "and where is this play area?");
					npcsay(script, player, n, "if i told you that, it wouldn't be a secret");
					int first = multi(script, player, n, false, //do not send over
						"tell me sonny, or i will hurt you",
						"what will make you tell me?",
						"well never mind, fluffs' loss");
					if (first == 0) {
						say(script, player, n, "tell me sonny, or i will hurt you");
						npcsay(script, player, n,
							"w..w..what? y..you wouldn't, a young lad like me",
							"i'd have you behind bars before nightfall");
						mes(script, "you decide it's best not to hurt the boy");
						delay(script, 3);
					} else if (first == 1) {
						say(script, player, n, "what will make you tell me?");
						npcsay(script, player, n,
							"well...now you ask, i am a bit short on cash");
						say(script, player, n, "how much?");
						npcsay(script, player, n, "100 coins should cover it");
						say(script, player, n, "100 coins!, why should i pay you?");
						npcsay(script, player, n, "you shouldn't, but i won't help otherwise",
							"i never liked that cat any way, so what do you say?");
						int second = multi(script, player, n, "i'm not paying you a penny",
							"ok then, i'll pay");
						if (second == 0) {
							npcsay(script, player, n,
								"ok then, i find another way to make money");
						} else if (second == 1) {
							if (player.getCarriedItems().getInventory().countId(ItemId.COINS.id()) >= 100) {
								say(script, player, n,
									"there you go, now where did you see fluffs?");
								npcsay(script, player,
									n,
									"i play at an abandoned lumber mill to the north..",
									"just beyond the jolly boar inn...",
									"i saw fluffs running around in there");
								say(script, player, n, "anything else?");
								npcsay(script, player,
									n,
									"well, you'll have to find a broken fence to get in",
									"i'm sure you can manage that");
								mes(script, "you give the lad 100 coins");
								delay(script, 3);
								// The coins may be gone by the end of the talk, a deliberate deviation (design §2, U182).
								if (player.getCarriedItems().remove(new Item(ItemId.COINS.id(), 100)) == -1) return;

								player.updateQuestStage(getQuestId(), 2);
							} else {
								say(script, player, n,
									"but i'll have to get some money first");
								npcsay(script, player, n, "i'll be waiting");
							}
						}
					} else if (first == 2) {
						say(script, player, n, "well, never mind, fluffs' loss");
						npcsay(script, player, n, "i'm sure my mum will get over it");
					}

					break;
				case 2:
				case 3:
					say(script, player, n, "where did you say you saw fluffs?");
					npcsay(script, player, n, "weren't you listerning?, i saw the flee bag...",
						"...in the old lumber mill just north east of here",
						"just walk past the jolly boar inn and you should find it");
					break;
				case -1:
					say(script, player, n, "hello again");
					npcsay(script, player, n, "you think you're tough do you?");
					say(script, player, n, "pardon?");
					npcsay(script, player, n, "i can beat anyone up");
					say(script, player, n, "really");
					mes(script, "the boy begins to jump around with his fists up");
					delay(script, 3);
					mes(script, "you decide it's best not to kill him just yet");
					delay(script, 3);
					break;
			}
		}
	}

	// All recreated/reconstructed
	private void freePlayerDialogue(Script script, Player player, Npc n) {
		if (n.getID() == NpcId.GERTRUDE.id()) {
			npcsay(script, player, n, "Hello again, adventurer",
				"i'm a bit busy now",
				"come back another time, please");
		} else if (n.getID() == NpcId.SHILOP.id() || n.getID() == NpcId.WILOUGH.id()) {
			npcsay(script, player, n, "i'm busy",
				"don't bother me around");
		} else if (n.getID() == NpcId.KANEL.id() || n.getID() == NpcId.PHILOP.id()) {
			// probably nothing
		}
	}

	@Override
	public boolean blockOpBound(Player player, GameObject obj, Integer click) {
		return obj.getID() == 199 && obj.getY() == 438;
	}

	@Override
	public void onOpBound(Script script, Player player, GameObject obj, Integer click) {
		if (obj.getID() == 199 && obj.getY() == 438) {
			if (player.getQuestStage(Quests.GERTRUDES_CAT) >= 2
				|| player.getQuestStage(Quests.GERTRUDES_CAT) == -1) {
				player.message("you find a crack in the fence");
				player.message("you walk through");
				if (player.getX() <= 50) {
					player.teleport(51, 438, false);
				} else {
					player.teleport(50, 438, false);
				}

			} else {
				player.message("you search the fence");
				player.message("but can't see a way through");
			}
		}
	}

	@Override
	public boolean blockTakeObj(Player player, GroundItem i) {
		return i.getID() == ItemId.GERTRUDES_CAT.id() && i.getY() == 2327;
	}

	@Override
	public void onTakeObj(Script script, Player player, GroundItem i) {
		if (i.getID() == ItemId.GERTRUDES_CAT.id() && i.getY() == 2327) {
			int damage = DataConversions.getRandom(script).nextInt(2) + 1;
			mes(script, "you attempt to pick up the cat");
			delay(script, 3);
			player.message("but the cat scratches you");
			player.damage(damage);

			say(script, player, null, "ouch");
			if (player.getQuestStage(Quests.GERTRUDES_CAT) >= 3
				|| player.getQuestStage(Quests.GERTRUDES_CAT) == -1) {
				return;
			}

			if (player.getCache().hasKey("cat_sardine")
				&& player.getCache().hasKey("cat_milk")) {
				mes(script, "the cats seems afraid to leave");
				delay(script, 3);
				mes(script, "she keeps meowing");
				delay(script, 3);
				mes(script, "in the distance you hear kittens purring");
				delay(script, 3);
			}
			if (!player.getCache().hasKey("cat_milk")) {
				player.message("the cats seems to be thirsty");
			}
			if (player.getCache().hasKey("cat_milk")
				&& !player.getCache().hasKey("cat_sardine")) {
				player.message("the cats seems to be hungry");
			}
		}
	}

	@Override
	public boolean blockUseObj(Player player, GroundItem item, Item myItem) {
		return (myItem.getCatalogId() == ItemId.MILK.id() || myItem.getCatalogId() == ItemId.SEASONED_SARDINE.id()
				|| myItem.getCatalogId() == ItemId.KITTENS.id()) && item.getID() == ItemId.GERTRUDES_CAT.id();
	}

	@Override
	public void onUseObj(Script script, Player player, GroundItem item, Item myItem) {
		if (player.getQuestStage(getQuestId()) != 2) {
			if (myItem.getCatalogId() == ItemId.MILK.id() && item.getID() == ItemId.GERTRUDES_CAT.id()) {
				player.message("the cat doesn't seem to be thirsty");
			}
			else if (myItem.getCatalogId() == ItemId.SEASONED_SARDINE.id() && item.getID() == ItemId.GERTRUDES_CAT.id()) {
				player.message("the cat doesn't seem to be hungry");
			}
			else if (myItem.getCatalogId() == ItemId.KITTENS.id() && item.getID() == ItemId.GERTRUDES_CAT.id()) {
				player.message("the cat doesn't seem to be lonely");
			}
			return;
		}
		if (myItem.getCatalogId() == ItemId.MILK.id() && item.getID() == ItemId.GERTRUDES_CAT.id()) {
			mes(script, "you give the cat some milk");
			delay(script, 3);
			mes(script, "she really enjoys it");
			delay(script, 3);
			mes(script, "but she now seems to be hungry");
			delay(script, 3);
			// The milk may be gone by the end of the wait, a deliberate deviation (design §2, U182).
			if (!player.getCarriedItems().hasCatalogID(ItemId.MILK.id())) return;
			player.getCache().store("cat_milk", true);
			var _ = player.getCarriedItems().remove(new Item(ItemId.MILK.id()));

		}
		else if (myItem.getCatalogId() == ItemId.SEASONED_SARDINE.id() && item.getID() == ItemId.GERTRUDES_CAT.id()) {
			if (player.getCache().hasKey("cat_milk")) {
				mes(script, "you give the cat the sardine");
				delay(script, 3);
				mes(script, "the cat gobbles it up");
				delay(script, 3);
				mes(script, "she still seems scared of leaving");
				delay(script, 3);
				// The sardine may be gone by the end of the wait, a deliberate deviation (design §2, U182).
				if (!player.getCarriedItems().hasCatalogID(ItemId.SEASONED_SARDINE.id())) return;
				player.getCache().store("cat_sardine", true);
				var _ = player.getCarriedItems().remove(new Item(ItemId.SEASONED_SARDINE.id()));

			}
		}
		else if (myItem.getCatalogId() == ItemId.KITTENS.id() && item.getID() == ItemId.GERTRUDES_CAT.id()) {
			mes(script, "you place the kittens by their mother");
			delay(script, 3);
			mes(script, "she purrs at you appreciatively");
			delay(script, 3);
			mes(script, "and then runs off home with her kittens");
			delay(script, 3);
			// The kittens may be gone by the end of the wait, a deliberate deviation (design §2, U182).
			if (player.getCarriedItems().remove(new Item(ItemId.KITTENS.id())) == -1) return;
			player.updateQuestStage(getQuestId(), 3);
			player.getCache().remove("cat_milk");
			player.getCache().remove("cat_sardine");
			player.getWorld().unregisterItem(item);
		}
	}

	@Override
	public boolean blockUseInv(Player player, Integer invIndex, Item item1, Item item2) {
		return compareItemsIds(item1, item2, ItemId.RAW_SARDINE.id(), ItemId.DOOGLE_LEAVES.id());
	}

	@Override
	public void onUseInv(Script script, Player player, Integer invIndex, Item item1, Item item2) {
		if (compareItemsIds(item1, item2, ItemId.RAW_SARDINE.id(), ItemId.DOOGLE_LEAVES.id())) {
			mes(script, "you rub the doogle leaves over the sardine");
			delay(script, 3);
			// The leaves or the sardine may be gone by the end of the rub, a deliberate deviation (design §2, U179).
			if (!ifheld(player, ItemId.DOOGLE_LEAVES.id(), 1) || !ifheld(player, ItemId.RAW_SARDINE.id(), 1)) return;
			var _ = player.getCarriedItems().remove(new Item(ItemId.DOOGLE_LEAVES.id()));
			var _ = player.getCarriedItems().remove(new Item(ItemId.RAW_SARDINE.id()));
			var _ = player.getCarriedItems().getInventory().add(new Item(ItemId.SEASONED_SARDINE.id()));
		}
	}

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return obj.getID() == 1039 || obj.getID() == 1041 || obj.getID() == 1040;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (obj.getID() == 1039) {
			mes(script, "you search the crate...");
			delay(script, 3);
			mes(script, "...but find nothing...");
			delay(script, 3);
			if (player.getCarriedItems().hasCatalogID(ItemId.KITTENS.id(), Optional.empty()) || !player.getCache().hasKey("cat_sardine")
				|| player.getQuestStage(getQuestId()) >= 3 || player.getQuestStage(getQuestId()) == -1) {
				//nothing
			} else {
				mes(script, "...you hear a cat's purring close by");
				delay(script, 3);
			}
		} else if (obj.getID() == 1041) {
			mes(script, "you search the barrel...");
			delay(script, 3);
			mes(script, "...but find nothing...");
			delay(script, 3);
			if (player.getCarriedItems().hasCatalogID(ItemId.KITTENS.id(), Optional.empty()) || !player.getCache().hasKey("cat_sardine")
				|| player.getQuestStage(getQuestId()) >= 3 || player.getQuestStage(getQuestId()) == -1) {
				//nothing
			} else {
				mes(script, "...you hear a cat's purring close by");
				delay(script, 3);
			}
		} else if (obj.getID() == 1040) {
			mes(script, "you search the crate...");
			delay(script, 3);
			if (player.getCarriedItems().hasCatalogID(ItemId.KITTENS.id(), Optional.empty()) || !player.getCache().hasKey("cat_sardine")
				|| player.getQuestStage(getQuestId()) >= 3 || player.getQuestStage(getQuestId()) == -1) {
				mes(script, "you find nothing...");
				delay(script, 3);
			} else {
				mes(script, "...and find two kittens");
				delay(script, 3);
				give(player, ItemId.KITTENS.id(), 1);
			}
		}

	}

	@Override
	public boolean blockDropObj(Player player, Integer invIndex, Item item, Boolean fromInventory) {
		return item.getCatalogId() == ItemId.KITTENS.id();
	}

	@Override
	public void onDropObj(Script script, Player player, Integer invIndex, Item item, Boolean fromInventory) {
		if (item.getCatalogId() == ItemId.KITTENS.id()) {
			mes(script, "you drop the kittens");
			delay(script, 3);
			mes(script, "they run back to the crate");
			delay(script, 3);
			var _ = player.getCarriedItems().remove(new Item(ItemId.KITTENS.id()));
		}
	}
}
