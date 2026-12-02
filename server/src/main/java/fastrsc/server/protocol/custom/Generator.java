package fastrsc.server.protocol.custom;

import fastrsc.server.player.Xp;
import fastrsc.server.protocol.ChatCipher;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.protocol.Outbound.AuctionListing;
import fastrsc.server.protocol.Outbound.ClanListed;
import fastrsc.server.protocol.Outbound.ClanRow;
import fastrsc.server.protocol.Outbound.Offered;
import fastrsc.server.protocol.Outbound.PartyListed;
import fastrsc.server.protocol.Outbound.PartyRow;
import fastrsc.server.protocol.Outbound.Shown;
import fastrsc.server.protocol.Outbox;
import java.util.List;

/**
 * {@code PayloadCustomGenerator.generate} (generators/impl/PayloadCustomGenerator.java): each of the engine's outbound
 * packets as the custom client is sent it, under the opcode each record names.
 */
public enum Generator implements fastrsc.server.protocol.Generator {
    INSTANCE;

    @Override
    public int opcode(Outbound p) {
        return p instanceof Outbound.FriendList ? EACH : p.opcode();
    }

    @Override
    public boolean write(Outbound packet, Outbox o) {
        switch (packet) {
            case Outbound.LogoutConfirm() -> {}
            case Outbound.Quests(var ids, var stages, var names) -> {
                o.writeByte(0).writeByte(ids.length);
                for (int i = 0; i < ids.length; i++) {
                    o.writeInt(ids[i]).writeInt(stages[i]).writeString(names[i]);
                }
            }
            case Outbound.QuestUpdate(var id, var stage, var list) -> {
                o.writeByte(1).writeInt(id).writeInt(stage);
            }
            case Outbound.WorldInfo(var serverIndex, var planeWidth, var planeHeight, var planeFloor, var distanceBetweenFloors) -> {
                o.writeShort(serverIndex).writeShort(planeWidth).writeShort(planeHeight).writeShort(planeFloor)
                        .writeShort(distanceBetweenFloors);
            }
            case Outbound.TeleBubble(var grab, var dx, var dy) -> {
                o.writeByte(grab ? 1 : 0).writeByte(dx).writeByte(dy);
            }
            case Outbound.ProgressBar(var interfaceId, var delay, var timesRepeat) -> {
                o.writeByte(interfaceId);
                if (interfaceId > 0 && interfaceId != 2) {
                    if (interfaceId == 1) {
                        o.writeShort(delay);
                    }
                    o.writeByte(timesRepeat);
                }
            }
            case Outbound.ExperienceToggle(var frozen) -> {
                o.writeByte(frozen ? 1 : 0);
            }
            case Outbound.BankOpen(var maxBankSize, var items) -> {
                o.writeShort(items.size()).writeShort(maxBankSize);
                for (int[] i : items) {
                    o.writeShort(i[0]).writeInt(i[1]);
                }
            }
            case Outbound.PrivacySettings(var blockChat, var blockPrivate, var blockTrade, var blockDuel, var hideStatus) -> {
                o.writeByte(blockChat).writeByte(blockPrivate).writeByte(blockTrade).writeByte(blockDuel);
            }
            case Outbound.Inventory(var items) -> {
                o.writeByte(items.size());
                for (Shown s : items) {
                    o.writeShort(s.id()).writeByte(s.wielded() ? 1 : 0).writeByte(s.noted() ? 1 : 0);
                    if (s.amount() > 0) {
                        o.writeInt(s.amount());
                    }
                }
            }
            case Outbound.StopSleep() -> {}
            case Outbound.InventoryUpdateItem(var slot, var item) -> {
                o.writeByte(slot);
                if (item.id() == 0 && item.amount() == 0) {
                    o.writeShort(0).writeShort(0).writeInt(0);
                    return true;
                }
                o.writeShort(item.id() + (item.wielded() ? 32768 : 0)).writeByte(item.noted() ? 1 : 0);
                if (item.amount() > 0) {
                    o.writeInt(item.amount());
                }
            }
            case Outbound.IgnoreList(var names, var formerNames) -> {
                o.writeByte(names.size());
                for (int i = 0; i < names.size(); i++) {
                    o.writeString(names.get(i)).writeString(names.get(i)).writeString(formerNames.get(i))
                            .writeString(formerNames.get(i));
                }
            }
            case Outbound.OnTutorial(var onTutorial) -> {
                o.writeByte(onTutorial ? 1 : 0);
            }
            case Outbound.IronMan(var interfaceId, var action, var type, var restriction) -> {
                o.writeByte(interfaceId).writeByte(action);
                if (action == 0) {
                    o.writeByte(type).writeByte(restriction);
                }
            }
            case Outbound.Fatigue(var serverFatigue) -> {
                o.writeShort(serverFatigue / 1500).writeShort(serverFatigue / 200);
            }
            case Outbound.OnBlackHole(var onBlackHole) -> {
                o.writeByte(onBlackHole ? 1 : 0);
            }
            case Outbound.InventoryRemoveItem(var slot) -> {
                o.writeByte(slot);
            }
            case Outbound.CombatStyle(var style) -> {
                o.writeByte(style);
            }
            case Outbound.ServerMessage(var icon, var type, var message) -> {
                o.writeInt(icon).writeByte(type).writeByte(0).writeString(message);
            }
            case Outbound.ServerMessageFrom(var icon, var type, var message, var sender) -> {
                o.writeInt(icon).writeByte(type).writeByte(1).writeString(message).writeString(sender).writeString(sender);
            }
            case Outbound.ServerMessageColoured(var icon, var type, var message, var sender, var colour) -> {
                boolean coloured = colour != null && !colour.isEmpty();
                o.writeInt(icon).writeByte(type).writeByte((sender != null ? 1 : 0) + (coloured ? 2 : 0)).writeString(message);
                if (sender != null) {
                    o.writeString(sender).writeString(sender);
                }
                if (coloured) {
                    o.writeString(colour);
                }
            }
            case Outbound.Box(var big, var message) -> {
                o.writeString(message);
            }
            case Outbound.AuctionClear() -> {
                o.writeByte(0);
            }
            case Outbound.AuctionChunk(var listings) -> {
                o.writeByte(1).writeShort(listings.size());
                for (AuctionListing l : listings) {
                    o.writeInt(l.auctionId()).writeInt(l.catalogId()).writeInt(l.amountLeft()).writeInt(l.price())
                            .writeByte(l.mine() ? 1 : 0);
                    if (!l.mine()) {
                        o.writeString(l.seller());
                    }
                    o.writeByte(l.hoursLeft());
                }
            }
            case Outbound.TradeWindow(var serverIndex) -> {
                o.writeShort(serverIndex);
            }
            case Outbound.TradeClose() -> {}
            case Outbound.TradeAccept(var other, var accepted) -> {
                o.writeByte(accepted ? 1 : 0);
            }
            case Outbound.TradeItems(var theirs, var mine, var notes) -> {
                writeOffer(o, theirs, notes);
                writeOffer(o, mine, notes);
            }
            case Outbound.TradeConfirm(var with, var theirs, var theirNotes, var mine, var myNotes) -> {
                o.writeString(with);
                writeOffer(o, theirs, theirNotes);
                writeOffer(o, mine, myNotes);
            }
            case Outbound.DuelWindow(var serverIndex) -> {
                o.writeShort(serverIndex);
            }
            case Outbound.DuelClose() -> {}
            case Outbound.DuelSettings(var options) -> {
                for (boolean b : options) {
                    o.writeByte(b ? 1 : 0);
                }
            }
            case Outbound.DuelAccept(var other, var accepted) -> {
                o.writeByte(accepted ? 1 : 0);
            }
            case Outbound.DuelOpponentItems(var items, var notes) -> {
                writeOffer(o, items, notes);
            }
            case Outbound.PartyInfo(var leader, var isLeader, var rows) -> {
                o.writeByte(0).writeString(leader).writeByte(isLeader ? 1 : 0).writeByte(rows.size());
                for (PartyRow r : rows) {
                    o.writeString(r.username()).writeByte(r.rank()).writeByte(r.online() ? 1 : 0).writeByte(r.hits())
                            .writeByte(r.maxHits()).writeByte(r.combatLevel()).writeByte(r.skull()).writeByte(r.dead())
                            .writeByte(r.shareLoot()).writeByte(r.members()).writeByte(r.inCombat()).writeByte(r.shareExp())
                            .writeLong(r.expShared());
                }
            }
            case Outbound.PartyLeave() -> {
                o.writeByte(1);
            }
            case Outbound.PartyInvitation(var inviter, var partyName) -> {
                o.writeByte(2).writeString(inviter).writeString(partyName);
            }
            case Outbound.PartyList(var parties) -> {
                o.writeByte(4).writeShort(parties.size());
                for (int i = 0; i < parties.size(); i++) {
                    PartyListed p = parties.get(i);
                    o.writeShort(p.id()).writeByte(p.size()).writeByte(p.allowSearchJoin()).writeInt(p.points()).writeShort(i + 1);
                }
            }
            case Outbound.PartySettings(var kick, var invite, var searchJoin, var allowed0, var allowed1) -> {
                o.writeByte(3).writeByte(kick).writeByte(invite).writeByte(searchJoin).writeByte(allowed0 ? 1 : 0)
                        .writeByte(allowed1 ? 1 : 0);
            }
            case Outbound.ClanInfo(var name, var tag, var leader, var isLeader, var rows) -> {
                o.writeByte(0).writeString(name).writeString(tag).writeString(leader).writeByte(isLeader ? 1 : 0).writeByte(rows.size());
                for (ClanRow r : rows) {
                    o.writeString(r.username()).writeByte(r.rank()).writeByte(r.online() ? 1 : 0);
                }
            }
            case Outbound.ClanLeave() -> {
                o.writeByte(1);
            }
            case Outbound.ClanInvitation(var inviter, var clanName) -> {
                o.writeByte(2).writeString(inviter).writeString(clanName);
            }
            case Outbound.ClanList(var clans) -> {
                o.writeByte(4).writeShort(clans.size());
                for (int i = 0; i < clans.size(); i++) {
                    ClanListed c = clans.get(i);
                    o.writeShort(c.id()).writeString(c.name()).writeString(c.tag()).writeByte(c.size()).writeByte(c.allowSearchJoin())
                            .writeInt(c.points()).writeShort(i + 1);
                }
            }
            case Outbound.ClanSettings(var kick, var invite, var searchJoin, var allowed0, var allowed1) -> {
                o.writeByte(3).writeByte(kick).writeByte(invite).writeByte(searchJoin).writeByte(allowed0 ? 1 : 0)
                        .writeByte(allowed1 ? 1 : 0);
            }
            case Outbound.ExpShared(var value) -> {
                o.writeShort(value);
            }
            case Outbound.DuelConfirm(var with, var theirs, var mine, var notes, var options) -> {
                o.writeString(with);
                writeOffer(o, theirs, notes);
                writeOffer(o, mine, notes);
                for (boolean b : options) {
                    o.writeByte(b ? 1 : 0);
                }
            }
            case Outbound.NpcKills(var total, var recentNpcId, var recentKills) -> {
                o.writeInt(total).writeInt(recentNpcId).writeInt(recentKills);
            }
            case Outbound.FriendUpdate(var name, var formerName, var onlineStatus, var worldName, var worldNumber) -> {
                o.writeString(name).writeString(formerName).writeByte(onlineStatus);
                if (!worldName.isEmpty()) {
                    o.writeString(worldName);
                }
            }
            case Outbound.FriendList l -> throw new IllegalStateException("a friend list goes out as its updates");
            case Outbound.IgnoreRenamed(var name, var formerName, var updateExisting) -> {
                o.writeString(name).writeString(name).writeString(formerName).writeString(formerName).writeByte(updateExisting ? 1 : 0);
            }
            case Outbound.TradeRequest(var icon, var sender) -> {
                o.writeInt(icon).writeByte(6).writeByte(1).writeString("").writeString(sender).writeString(sender);
            }
            case Outbound.BankPreset(var slot, var inventory, var equipment) -> {
                o.writeShort(slot);
                for (Shown s : inventory) {
                    if (s == null) {
                        o.writeByte(-1);
                        continue;
                    }
                    o.writeShort(s.id()).writeByte(s.noted() ? 1 : 0);
                    if (s.amount() > 0) {
                        o.writeInt(s.amount());
                    }
                }
                for (Shown s : equipment) {
                    if (s == null) {
                        o.writeByte(-1);
                        continue;
                    }
                    o.writeShort(s.id());
                    if (s.amount() > 0) {
                        o.writeInt(s.amount());
                    }
                }
            }
            case Outbound.EquipmentStats(var armour, var aim, var power, var magic, var prayer) -> {
                o.writeByte(armour).writeByte(aim).writeByte(power).writeByte(magic).writeByte(prayer);
                o.writeInt(armour).writeInt(aim).writeInt(power).writeInt(magic).writeInt(prayer);
            }
            // The prayer and the magic are the struct's getters' (PayloadCustomGenerator.java:221-222, :247-248).
            case Outbound.Stats s -> {
                for (int i = 0; i < s.current().length; i++) {
                    o.writeByte(s.shownCurrent(i));
                }
                for (int i = 0; i < s.max().length; i++) {
                    o.writeByte(s.shownMax(i));
                }
                for (long v : s.xp()) {
                    o.writeInt(Xp.customWire(v));
                }
                o.writeByte(s.questPoints());
            }
            case Outbound.Experience(var skill, var xp) -> {
                o.writeByte(skill).writeInt(Xp.customWire(xp));
            }
            case Outbound.Stat(var skill, var current, var max, var xp) -> {
                o.writeByte(skill).writeByte(current).writeByte(max).writeInt(Xp.customWire(xp));
            }
            case Outbound.PrivateMessage(
                    var name, var formerName, var icon, var iconAuthentic, var message, var worldNumber, var sentCount) -> {
                o.writeString(name).writeString(formerName).writeInt(icon).write(ChatCipher.encode(message));
            }
            case Outbound.GlobalPrivateMessage(var sender, var icon, var iconAuthentic, var message, var worldNumber, var sentCount) -> {
                String from = "Global$" + sender;
                o.writeString(from).writeString(from).writeInt(icon).write(ChatCipher.encode(message));
            }
            case Outbound.PrivateMessageSent(var name, var message) -> {
                o.writeString(name).write(ChatCipher.encode(message));
            }
            case Outbound.OpenPkPoints(var amount) -> {
                o.writeLong(amount);
            }
            case Outbound.CantLogout() -> {}
            case Outbound.OpenPkPointsToGpRatio() -> {}
            case Outbound.Yoptin() -> {}
            case Outbound.WelcomeInfo(var lastIp, var daysSinceLogin, var daysSinceRecoveryChange) -> {
                o.writeString(lastIp).writeShort(daysSinceLogin);
                boolean recent = daysSinceRecoveryChange >= 0 && daysSinceRecoveryChange < 14;
                o.writeShort(recent ? 14 - daysSinceRecoveryChange : 0);
            }
            case Outbound.KillAnnouncement(var victim, var attacker, var killType) -> {
                o.writeString(victim).writeString(attacker).writeInt(killType);
            }
            case Outbound.ShopOpen(
                    var general, var sellModifier, var buyModifier, var stockSensitivity, var ids, var amounts, var baseAmounts) -> {
                o.writeByte(ids.length).writeByte(general ? 1 : 0).writeByte(sellModifier).writeByte(buyModifier)
                        .writeByte(stockSensitivity);
                for (int i = 0; i < ids.length; i++) {
                    o.writeShort(ids[i]).writeShort(amounts[i]).writeShort(baseAmounts[i]);
                }
            }
            case Outbound.PlaySound(var name) -> {
                o.writeString(name);
            }
            case Outbound.PrayersActive(var active) -> {
                for (boolean b : active) {
                    o.writeByte(b ? 1 : 0);
                }
            }
            case Outbound.TickEnd() -> {}
            case Outbound.BankUpdate(var slot, var id, var amount) -> {
                o.writeByte(slot).writeShort(amount == 0 ? 0 : id).writeInt(amount);
            }
            case Outbound.InventoryAfterWithdraw(var inventory) -> {
                write(inventory, o);
            }
            case Outbound.ExperienceChange(var skill, var current, var max, var xp) -> {
                o.writeByte(skill).writeByte(current).writeByte(max).writeInt(Xp.customWire(xp));
            }
            case Outbound.UnlockedAppearances(var skinColours) -> {
                o.writeInt(0).writeInt(0).writeInt(skinColours.length).writeInt(0).writeInt(0).writeInt(0);
                o.startBits();
                for (boolean b : skinColours) {
                    o.writeBits(b ? 1 : 0, 1);
                }
                o.finishBits();
            }
            case Outbound.Equipment(var count, var worn) -> {
                o.writeByte(count);
                for (int[] w : worn) {
                    o.writeByte(w[0]).writeShort(w[1]);
                    if (w[2] > 0) {
                        o.writeInt(w[2]);
                    }
                }
            }
            case Outbound.EquipmentUpdate(var slot, var id, var amount) -> {
                o.writeByte(slot).writeShort(id);
                if (id != 0xFFFF && amount > 0) {
                    o.writeInt(amount);
                }
            }
            case Outbound.GameSettings(var camera, var mouse, var sound, var custom, var pkMode, var pkChanges) -> {
                o.writeByte(camera).writeByte(mouse).writeByte(sound).write(custom);
            }
            case Outbound.Menu(var options) -> {
                o.writeByte(options.size());
                for (String s : options) {
                    o.writeString(s);
                }
            }
            case Outbound.SleepFatigue(var serverFatigue, var custom) -> {
                o.write(custom);
            }
            case Outbound.SystemUpdate(var seconds, var ticksLeft) -> {
                o.writeShort((int) (((double) seconds / 32D) * 50));
            }
            case Outbound.Built(var opcode, var payload) -> {
                o.write(payload);
            }
        }
        return true;
    }

    private static void writeOffer(Outbox o, List<Offered> items, boolean notes) {
        o.writeByte(items.size());
        for (Offered i : items) {
            o.writeShort(i.id());
            if (notes) {
                o.writeByte(i.noted() ? 1 : 0);
            }
            o.writeInt(i.amount());
        }
    }
}
