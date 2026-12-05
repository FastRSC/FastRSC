package fastrsc.content.plugins.authentic.quests.members.undergroundpass.obstacles;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.constants.Quests;
import fastrsc.content.api.constants.Skill;
import fastrsc.content.api.event.DelayedEvent;
import fastrsc.content.api.event.rsc.DuplicationStrategy;
import fastrsc.content.api.model.Point;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.model.entity.update.ChatMessage;
import fastrsc.content.api.model.world.Area;
import fastrsc.content.api.model.world.Areas;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.triggers.OpLocTrigger;
import fastrsc.content.api.util.rsc.DataConversions;
import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;

import java.util.Optional;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;
import fastrsc.content.runtime.Detached;

public class UndergroundPassObstaclesMap3 implements OpLocTrigger {
	private static final Logger LOGGER = LogManager.getLogger(UndergroundPassObstaclesMap3.class);
	/**
	 * OBJECT IDs
	 **/
	public static int[] CAGES = {888, 887};
	public static int ZAMORAKIAN_TEMPLE_DOOR = 869;
	public static final int DEMONS_CHEST_OPEN = 911;
	public static final int DEMONS_CHEST_CLOSED = 912;

	public static final int [] PIT_COORDS = {802, 3469};
	public static final Area boundArea = new Area(794, 800, 3467, 3471);

	private final int BASE_TICK = 640;

	@Override
	public boolean blockOpLoc(Player player, GameObject obj, String command) {
		return inArray(obj.getID(), CAGES) || obj.getID() == DEMONS_CHEST_CLOSED || obj.getID() == ZAMORAKIAN_TEMPLE_DOOR;
	}

	@Override
	public void onOpLoc(Script script, Player player, GameObject obj, String command) {
		if (inArray(obj.getID(), CAGES)) {
			if (obj.getID() == CAGES[1]) {
				player.message("the man seems to be entranced");
				mes(script, "the cage is locked");
				delay(script, 3);
				Npc souless = ifnearvisnpc(script, player, NpcId.SOULESS_HUMAN.id(), 6);
				if (souless != null) {
					npcsay(script, player, souless, "kuluf ali monopiate");
				}
				mes(script, "you search through the bottom of the cage");
				delay(script, 3);
				if (!player.getCache().hasKey("cons_on_doll")) {
					player.message("but the souless bieng bites into your arm");
					if (player.getCarriedItems().getEquipment().hasEquipped(ItemId.KLANKS_GAUNTLETS.id())) {
						player.message("klanks gaunlett protects you");
					} else {
						player.damage(((int) getCurrentLevel(player, Skill.HITS.id()) / 10) + 5);
						say(script, player, null, "aaarrgghh");
					}
				}
				if (!player.getCarriedItems().hasCatalogID(ItemId.IBANS_CONSCIENCE.id(), Optional.of(false)) && !player.getCache().hasKey("cons_on_doll")) {
					player.message("you find the remains of a dove");
					give(player, ItemId.IBANS_CONSCIENCE.id(), 1);
				} else {
					//kosher was separated lol
					if (player.getCarriedItems().getEquipment().hasEquipped(ItemId.KLANKS_GAUNTLETS.id())) {
						player.message("but you find find nothing");
					} else {
						player.message("you find nothing");
					}
				}
			}
			else if (obj.getID() == CAGES[0]) {
				player.message("the man seems to be entranced");
				mes(script, "the cage is locked");
				delay(script, 3);
				Npc souless = ifnearvisnpc(script, player, NpcId.SOULESS_HUMAN.id(), 6);
				if (souless != null) {
					npcsay(script, player, souless, "kuluf ali monopiate");
				}
				mes(script, "you search through the bottom of the cage");
				delay(script, 3);
				player.message("but the souless bieng bites into your arm");
				if (player.getCarriedItems().getEquipment().hasEquipped(ItemId.KLANKS_GAUNTLETS.id())) {
					player.message("klanks gaunlett protects you");
					player.message("but you find find nothing");
				} else {
					player.damage(((int) getCurrentLevel(player, Skill.HITS.id()) / 10) + 5);
					say(script, player, null, "aaarrgghh");
					player.message("you find nothing");
				}
			}
		}
		else if (obj.getID() == DEMONS_CHEST_CLOSED) {
			mes(script, "you attempt to open the chest");
			delay(script, 3);
			if (player.getCarriedItems().hasCatalogID(ItemId.AMULET_OF_OTHAINIAN.id(), Optional.of(false))
				&& player.getCarriedItems().hasCatalogID(ItemId.AMULET_OF_DOOMION.id(), Optional.of(false))
				&& player.getCarriedItems().hasCatalogID(ItemId.AMULET_OF_HOLTHION.id(), Optional.of(false)) && !player.getCache().hasKey("shadow_on_doll")) {
				mes(script, "the three amulets glow red in your satchel");
				delay(script, 3);
				// The amulets may be gone by the end of the wait, a deliberate deviation (design §2, U179).
				if (!ifheld(player, ItemId.AMULET_OF_OTHAINIAN.id(), 1) || !ifheld(player, ItemId.AMULET_OF_DOOMION.id(), 1) || !ifheld(player, ItemId.AMULET_OF_HOLTHION.id(), 1)) return;
				var _ = player.getCarriedItems().remove(new Item(ItemId.AMULET_OF_OTHAINIAN.id()));
				var _ = player.getCarriedItems().remove(new Item(ItemId.AMULET_OF_DOOMION.id()));
				var _ = player.getCarriedItems().remove(new Item(ItemId.AMULET_OF_HOLTHION.id()));
				player.message("you place them on the chest and the chest opens");
				changeloc(obj, new GameObject(obj.getWorld(), obj.getLocation(), DEMONS_CHEST_OPEN, obj.getDirection(), obj.getType()));
				addloc(obj.getWorld(), obj.getLoc(), (int) config(script).scaledGameMs(2000));
				delay(script, 2);
				player.message("inside you find a strange dark liquid");
				give(player, ItemId.IBANS_SHADOW.id(), 1);
			} else {
				player.message("but it's magically sealed");
			}
		}
		else if (obj.getID() == ZAMORAKIAN_TEMPLE_DOOR) {
			if (player.getX() <= 792) {
				if (player.getQuestStage(Quests.UNDERGROUND_PASS) == -1 &&
					!config(script).LOCKED_POST_QUEST_REGIONS_ACCESSIBLE) {
					mes(script, "the temple is in ruins...");
					delay(script, 3);
					player.message("...you cannot enter");
					return;
				}
				if (player.getCarriedItems().getEquipment().hasEquipped(ItemId.ROBE_OF_ZAMORAK_TOP.id())
					&& player.getCarriedItems().getEquipment().hasEquipped(ItemId.ROBE_OF_ZAMORAK_BOTTOM.id())) {
					changeloc(obj, new GameObject(obj.getWorld(), obj.getLocation(), 914, obj.getDirection(), obj.getType()));
					addloc(obj.getWorld(), obj.getLoc(), (int) config(script).scaledGameMs(3000));
					player.teleport(792, 3469);
					delay(script);
					player.teleport(795, 3469);
					mes(script, "you pull open the large doors");
					delay(script, 3);
					player.message("and walk into the temple");
					if (player.getQuestStage(Quests.UNDERGROUND_PASS) == 7 || (player.getCache().hasKey("poison_on_doll") && player.getCache().hasKey("cons_on_doll")
						&& player.getCache().hasKey("ash_on_doll") && player.getCache().hasKey("shadow_on_doll"))) {
						if (player.getQuestStage(Quests.UNDERGROUND_PASS) == 6) {
							player.updateQuestStage(Quests.UNDERGROUND_PASS, 7);
						}
						player.message("Iban seems to sense danger");
						mes(script, "@yel@Iban: who dares bring the witches magic into my temple");
						delay(script, 3);
						mes(script, "his eyes fixate on you as he raises his arm");
						delay(script, 3);
						mes(script, "@yel@Iban: an imposter dares desecrate this sacred place..");
						delay(script, 3);
						mes(script, "@yel@Iban: ..home to the only true child of zamorak");
						delay(script, 3);
						mes(script, "@yel@Iban: join the damned, mortal");
						delay(script, 3);
						player.message("iban raises his staff to the air");
						mes(script, "a blast of energy comes from ibans staff");
						delay(script, 3);
						player.message("you are hit by ibans magic bolt");
						displayTeleportBubble(player, player.getX() + 1, player.getY(), true);
						player.damage((int)Math.floor(getCurrentLevel(player, Skill.HITS.id())/10.0) + 4 + DataConversions.random(script, -1,1));
						say(script, player, null, "aarrgh");
						mes(script, "@yel@Iban:die foolish mortal");
						delay(script, 3);
						long start = player.getWorld().gameTime();
						Area area = Areas.getArea("ibans_room");
						int delayMs = BASE_TICK;
						player.getWorld().getServer().getGameEventHandler().add(new DelayedEvent(player.getWorld(), player, delayMs, "Iban's chamber event", DuplicationStrategy.ONE_PER_MOB) {
							@Override
							public void run() {
								/* Time-out fail, handle appropriately */
								if (getOwner().getWorld().gameTime() - start > 1000 * 60 * 2 && getOwner().getLocation().inBounds(boundArea.getMinX(), boundArea.getMinY(),
									boundArea.getMaxX(), boundArea.getMaxY())) {
									getOwner().message("you're blasted out of the temple");
									getOwner().message("@yel@Iban: and stay out");
									getOwner().teleport(790, 3469);
									stop();
								}
								/* If player has logged out or not region area */
								else if (getOwner().isRemoved() || !getOwner().getLocation().inBounds(boundArea.getMinX(), boundArea.getMinY() - 3,
									boundArea.getMaxX() + 4, boundArea.getMaxY() + 3)) {
									stop();
								}
								/* ends it */
								else if (getOwner().getAttribute("iban_bubble_show", false)) {
									stop();
								}
								else {
									/* Get random point on the area */
									Point blastPosition = new Point(
										DataConversions.random(Detached.NO_SCRIPT, area.getMinX(), area.getMaxX()),
										DataConversions.random(Detached.NO_SCRIPT, area.getMinY(), area.getMaxY()));
									ActionSender.sendTeleBubble(getOwner(), blastPosition.getX(), blastPosition.getY(), true);
									if (getOwner().getLocation().withinRange(blastPosition, 1)) {
										/* Blast hit */
										int ibanDmg = (int)Math.floor(getCurrentLevel(getOwner(), Skill.HITS.id())/10.0) + 4 + DataConversions.random(Detached.NO_SCRIPT, -1,1);
										boolean willDie = ibanDmg >= getCurrentLevel(getOwner(), Skill.HITS.id());
										getOwner().damage(ibanDmg);
										if(!willDie) {
											getOwner().teleport(795, 3469); // insert the coords
											getOwner().getUpdateFlags().setChatMessage(new ChatMessage(getOwner(), "aarrgh"));
											getOwner().message("you're blasted back to the door");
										}
									}
								}
							}
						});
					} else {
						player.message("inside iban stands preaching at the alter");
					}
				} else {
					mes(script, "The door refuses to open");
					delay(script, 3);
					player.message("only followers of zamorak may enter");
				}
			} else {
				changeloc(obj, new GameObject(obj.getWorld(), obj.getLocation(), 914, obj.getDirection(), obj.getType()));
				addloc(obj.getWorld(), obj.getLoc(), config(script).GAME_TICK * 5);
				player.teleport(794, 3469);
				delay(script);
				player.teleport(791, 3469);
				delay(script, 2);
				player.message("you pull open the large doors");
				player.message("and walk out of the temple");
			}
		}
	}
}
