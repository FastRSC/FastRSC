package fastrsc.content.plugins.custom.misc;

import fastrsc.content.api.constants.ItemId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.model.container.Item;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.npc.NpcInteraction;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.content.api.net.rsc.handlers.ItemUseOnItem;
import fastrsc.content.plugins.authentic.commands.RegularPlayer;
import fastrsc.content.api.plugins.triggers.OpInvTrigger;
import fastrsc.content.api.plugins.triggers.UseInvTrigger;
import fastrsc.content.api.plugins.triggers.UseNpcTrigger;
import fastrsc.content.api.plugins.triggers.UsePlayerTrigger;
import fastrsc.content.api.util.rsc.MessageType;

import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

// Fluffs is an unobtainable item, so it's safe to use them as a moderator tool.
// Even if someone got Fluffs, they don't do anything very powerful.
// All dialogue and behaviours in this file are inauthentic.
public class Fluffs implements UsePlayerTrigger, OpInvTrigger, UseNpcTrigger, UseInvTrigger {
	@Override
	public void onUsePlayer(Script script, Player player, Player otherPlayer, Item item) {
		if (item.getCatalogId() == ItemId.GERTRUDES_CAT.id()) {
			// staff_item_fluffs off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
			if (player.hasElevatedPriveledges() && fastrsc.content.api.util.StaffRank.item(player, "fluffs")) {
				// Its staff row, a deliberate deviation (design §2, D-staff-audit).
				fastrsc.content.api.util.StaffRank.used(player, "fluffs", otherPlayer, "released", "on", otherPlayer.getUsername());
				player.face(otherPlayer);

				thinkbubble(script, item);
				player.playerServerMessage(MessageType.QUEST, "You release Fluffs upon " + otherPlayer.getUsername());
				otherPlayer.playerServerMessage(MessageType.QUEST, "fluffs looks at you with great anger...");
				delay(script, 3);
				thinkbubble(script, item);
				player.playerServerMessage(MessageType.QUEST, "@yel@Fluffs: @ran@MRRROAOAOUWW!! @dre@ARE YOU BOTTING?? ARE YOU A BOTTER???");
				otherPlayer.playerServerMessage(MessageType.QUEST, "@yel@Fluffs: @ran@MRRROAOAOUWW!! @dre@ARE YOU BOTTING?? ARE YOU A BOTTER???");
				delay(script, 3);
				thinkbubble(script, item);
				player.playerServerMessage(MessageType.QUEST, "@yel@Fluffs: if u are not a botter myeow, then please answers this question nya");
				otherPlayer.playerServerMessage(MessageType.QUEST, "@yel@Fluffs: if u are not a botter myeow, then please answers this question nya");
				delay(script, 3);
				thinkbubble(script, item);
				player.playerServerMessage(MessageType.QUEST, "@yel@Fluffs: what food do i think is most delicious? :3");
				otherPlayer.playerServerMessage(MessageType.QUEST, "@yel@Fluffs: what food do i think is most delicious? :3");
				delay(script, 3);
				thinkbubble(script, item);
			}
		}
	}

	@Override
	public void onOpInv(Script script, Player player, Integer invIndex, Item item, String command) {
		player.playerServerMessage(MessageType.QUEST, "Fluffs looks kind of annoyed, but tolerates your gentle caress");
		// staff_item_fluffs off answers staff as a player, a deliberate deviation (design §2, D-staff-items).
		if (player.hasElevatedPriveledges() && fastrsc.content.api.util.StaffRank.item(player, "fluffs")) {
			if (player.getWorld().getPlayers().size() > 1) {
				// Its staff row, a deliberate deviation (design §2, D-staff-audit).
				fastrsc.content.api.util.StaffRank.used(player, "fluffs", null, "players", "online");
				player.playerServerMessage(MessageType.QUEST, "Eventually, Fluffs meows and you think you can hear the names of all players online?");
				RegularPlayer.queryOnlinePlayers(player, true, false);
			} else {
				// fluffs' pronouns are she/her according to Gertrude's transcript
				player.playerServerMessage(MessageType.QUEST, "Eventually, Fluffs meows and you think you can hear her say something?");
				delay(script, 3);
				player.playerServerMessage(MessageType.QUEST, "@yel@Fluffs: @dre@... It's just you and me, kid.");
				delay(script, 2);
				player.playerServerMessage(MessageType.QUEST, "@yel@Fluffs: Could we go visit Gertrude some time?");
			}
		}
	}

	@Override
	public boolean blockUsePlayer(Player player, Player otherPlayer, Item item) {
		return item.getCatalogId() == ItemId.GERTRUDES_CAT.id();
	}

	@Override
	public boolean blockOpInv(Player player, Integer invIndex, Item item, String command) {
		return item.getCatalogId() == ItemId.GERTRUDES_CAT.id();
	}

	@Override
	public boolean blockUseNpc(Player player, Npc npc, Item item) {
		return npc.getID() == NpcId.GERTRUDE.id() && item.getCatalogId() == ItemId.GERTRUDES_CAT.id();
	}

	@Override
	public void onUseNpc(Script script, Player player, Npc npc, Item item) {
		NpcInteraction interaction = NpcInteraction.NPC_TALK_TO;
		NpcInteraction.setInteractions(npc, player, interaction);
		npcsay(script, player, npc, "Oh Fluffs!! It's so good to see you.");
		mes(script, "Fluffs jumps out of your sack and rubs against Gertrude's legs, purring");
		if (player.getCarriedItems().getInventory().hasInInventory(item.getCatalogId())) {
			var _ = player.getCarriedItems().remove(new Item(item.getCatalogId()));
		}
		delay(script, 4);
		npcsay(script, player, npc, "I trust you've been taking good care of Fluffs?");
		say(script, player, npc, "Of course. She's very precious and useful.");
		say(script, player, npc, "I can tell why you love her so much.");
		delay(script);
		mes(script, "Fluffs seems to be very much at home and doesn't want to leave.");
		delay(script, 5);
		say(script, player, npc, "... I can let you have her for a bit if you'd like");
		delay(script);
		npcsay(script, player, npc, "That would be wonderful, thankyou.");
		npcsay(script, player, npc, "I understand she is a very important kitty these days");
		npcsay(script, player, npc, "with a very important job.");
		npcsay(script, player, npc, "If you need her again, you know how to get her.");
		say(script, player, npc, "1093.");
	}

	@Override
	public void onUseInv(Script script, Player player, Integer invIndex, Item item1, Item item2) {
		// TODO: make fluffs do some amazing moderator tool thing when using ball of wool on her
		mes(script, "Fluffs plays with the ball of wool and purrs");
		delay(script, 2);
		mes(script, "@whi@" + player.getUsername() + ": It'd be really cool if you did something useful with that!");
		delay(script, 2);
		mes(script, "@yel@Fluffs: Are you not entertained?");
	}

	@Override
	public boolean blockUseInv(Player player, Integer invIndex, Item item1, Item item2) {
		return compareItemsIds(item1, item2, ItemId.GERTRUDES_CAT.id(), ItemId.BALL_OF_WOOL.id());
	}

}
