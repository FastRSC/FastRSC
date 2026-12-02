package fastrsc.server.player;

import fastrsc.server.CheckResult;
import fastrsc.server.action.Actions;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;
import fastrsc.world.config.ServerConfig;
import fastrsc.world.defs.ItemDef;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Consumer;

/**
 * {@code BankHandler} (handlers/BankHandler.java) for the custom client: 212 close, 22 withdraw, 23
 * deposit, 24 deposit the inventory, 26 deposit the equipment, 27 save a preset, 28 load one; and the
 * {@code Bank} operations they run (model/container/Bank.java:402-710).
 */
final class BankPackets {

    /** {@code MessageType.QUEST}'s id. */
    private static final int QUEST = 3;

    private final GameWorld world;
    private final ServerConfig config;
    private final WorldEntry entry;
    private final Items items;
    private final Actions actions;
    private final Consumer<Player> save;

    BankPackets(GameWorld world, WorldEntry entry, Items items, Actions actions, Consumer<Player> save) {
        this.world = world;
        this.config = world.config;
        this.entry = entry;
        this.items = items;
        this.actions = actions;
        this.save = save;
    }

    /** {@code BankHandler.process} (BankHandler.java:17-176). */
    void handle(Player p, fastrsc.server.protocol.Inbound.Bank b) {
        if (!passBankCheck(p, actions)) {
            return;
        }
        switch (b.op()) {
            case BANK_CLOSE -> actions.resetBank(p);
            case BANK_WITHDRAW -> {
                int catalogId = b.catalogID();
                int amount = b.amount();
                if (catalogId < 0 || catalogId >= world.image.definitions().items().size() || amount <= 0) {
                    return;
                }
                boolean wantsNotes = false;
                if (config.bank().wantBankNotes()) {
                    wantsNotes = b.noted();
                    if (p.cache.containsKey("qol_optout") && wantsNotes) {
                        p.send(new Outbound.ServerMessage(0, QUEST, "Sorry, but you may not withdraw bank notes, as your account is opted out of QoL features."));
                        p.send(new Outbound.ServerMessage(0, QUEST, "Consider using an original RSC client so that you don't see the option."));
                        wantsNotes = false;
                    }
                }
                withdraw(p, catalogId, amount, wantsNotes, true);
            }
            case BANK_DEPOSIT -> {
                int catalogId = b.catalogID();
                int amount = b.amount();
                if (catalogId < 0 || catalogId >= world.image.definitions().items().size()) {
                    return;
                }
                deposit(p, catalogId, amount, true);
            }
            case BANK_DEPOSIT_ALL_FROM_INVENTORY -> {
                if (!config.bank().wantCustomBanks()) {
                    return;
                }
                // Bank.java:402-415: from the last slot back.
                for (int i = p.inventory.size(); i-- > 0; ) {
                    Item item = p.inventory.get(i);
                    deposit(p, item.id, item.amount, true);
                }
            }
            case BANK_DEPOSIT_ALL_FROM_EQUIPMENT -> {
                if (!config.custom().wantEquipmentTab() || !config.bank().wantCustomBanks()) {
                    return;
                }
                depositAllFromEquipment(p);
            }
            case BANK_SAVE_PRESET -> {
                if (!config.custom().wantEquipmentTab() || !(config.custom().wantBankPresets() && config.bank().wantCustomBanks())) {
                    return;
                }
                int slot = b.presetSlot();
                if (slot < 0 || slot >= Player.BANK_PRESETS) {
                    return;
                }
                savePreset(p, slot);
            }
            case BANK_LOAD_PRESET -> {
                if (!config.custom().wantEquipmentTab() || !(config.custom().wantBankPresets() && config.bank().wantCustomBanks())) {
                    return;
                }
                // Unscaled, unlike the logout cool-down (BankHandler.java:123).
                if (world.gameTime() - p.lastExchangeTime < 2000) {
                    Items.message(p, "You are acting too quickly, please wait 2 seconds between actions");
                    return;
                }
                int slot = b.presetSlot();
                if (slot < 0 || slot >= Player.BANK_PRESETS) {
                    return;
                }
                p.lastExchangeTime = world.gameTime();
                loadPreset(p, slot);
            }
            default -> {}
        }
    }

    /**
     * {@code BankHandler}'s tests before any of its opcodes (BankHandler.java:19-38): no Ultimate Ironman, nothing busy,
     * the bank open. A banker opens it only past the PIN ({@code Bankers.java:79-87}), so an open bank is also a PIN entered.
     * The bank is closed on a refusal.
     */
    static boolean passBankCheck(Player p, Actions actions) {
        if (p.ironMan == 2) {
            // IronmanMode.Ultimate (IronmanMode.java:6).
            Items.message(p, "As an Ultimate Ironman, you cannot use the bank.");
            actions.resetBank(p);
            return false;
        }
        if (p.busy || p.ranging() || p.trade.active || p.duel.active || p.inCombat()) {
            actions.resetBank(p);
            return false;
        }
        if (!p.accessingBank) {
            actions.resetBank(p);
            return false;
        }
        return true;
    }

    /** {@code ItemDefinition.isNoteable} (ItemDefinition.java:470). */
    private static boolean noteable(ItemDef d) {
        return !d.isStackable() && (!d.isUntradable() || d.isNoteable());
    }

    /**
     * {@code Bank.withdrawItemToInventory} (Bank.java:452-529): from the last stack of the id, as much as fits; for a
     * custom client the bank first, then the inventory slot by slot or all at once, for any other the inventory first
     * (:509-527).
     */
    private void withdraw(Player p, int catalogId, int requestedAmount, boolean wantsNotes, boolean update) {
        if (p.bank.isEmpty()) {
            return;
        }
        Item bankItem = null;
        for (int i = p.bank.size() - 1; i >= 0; i--) {
            if (p.bank.get(i).id == catalogId) {
                bankItem = p.bank.get(i);
                break;
            }
        }
        if (bankItem == null) {
            return;
        }
        int amountToWithdraw = Math.min(requestedAmount, bankItem.amount);
        ItemDef def = items.def(bankItem.id);
        if (def == null) {
            return;
        }
        boolean withdrawNoted = wantsNotes && noteable(def);
        int required = items.requiredInventorySlots(p, bankItem.id, amountToWithdraw, withdrawNoted);
        int free = Player.INVENTORY_SIZE - p.inventory.size();
        boolean limitedSlots = false;
        if (required > free) {
            if (def.isStackable() || withdrawNoted) {
                Items.message(p, "You don't have room to hold everything!");
                return;
            }
            amountToWithdraw = free;
            limitedSlots = true;
        }
        if (!p.profile.bankWithdrawInventoryFirst()) {
            if (!items.bankRemove(p, bankItem.id, amountToWithdraw, update)) {
                return;
            }
            addToInventory(p, bankItem.id, withdrawNoted, def, amountToWithdraw, update);
            if (limitedSlots && requestedAmount > amountToWithdraw) {
                Items.message(p, "You don't have room to hold everything!");
            }
            return;
        }
        addToInventory(p, bankItem.id, withdrawNoted, def, amountToWithdraw, update);
        if (limitedSlots && requestedAmount > amountToWithdraw) {
            Items.message(p, "You don't have room to hold everything!");
        }
        // The stack was found above and adding to the inventory only ever puts back into the bank.
        if (!items.bankRemove(p, bankItem.id, amountToWithdraw, update)) {
            throw new IllegalStateException("the bank stack of item " + bankItem.id + ", found above, is gone before its removal");
        }
    }

    /** {@code Bank.addToInventory} (Bank.java:589-630), then the whole inventory, which only the custom client is sent (:627-629). */
    private void addToInventory(Player p, int id, boolean noted, ItemDef def, int amount, boolean update) {
        if (def.isStackable() || noted) {
            if (Player.INVENTORY_SIZE - p.inventory.size() < items.requiredInventorySlots(p, id, amount, noted)) {
                Items.message(p, "You don't have room to hold everything!");
                return;
            }
            if (!items.inventoryAdd(p, id, amount, noted, update)) {
                if (p.profile.maxItemId() < id) {
                    return;
                }
                // Back into the bank, without reading the answer, as Bank.java:606.
                var _ = items.bankAdd(p, id, amount, true);
            }
        } else {
            for (int i = 1; i <= amount; i++) {
                if (Player.INVENTORY_SIZE - p.inventory.size() < items.requiredInventorySlots(p, id, 1, noted)) {
                    Items.message(p, "You don't have room to hold everything!");
                    return;
                }
                if (!items.inventoryAdd(p, id, 1, noted, update)) {
                    if (p.profile.maxItemId() < id) {
                        break;
                    }
                    // As Bank.java:621.
                    var _ = items.bankAdd(p, id, 1, true);
                    break;
                }
            }
        }
        if (update) {
            p.send(new Outbound.InventoryAfterWithdraw(entry.inventory(p)));
        }
    }

    /**
     * {@code Bank.depositItemFromInventory} (Bank.java:533-586): as much as the inventory holds, from its
     * last slot of the id; a certificate as its five items where the player asked for that.
     */
    private void deposit(Player p, int catalogId, int requestedAmount, boolean update) {
        int held = 0;
        for (Item i : p.inventory) {
            if (i.id == catalogId) {
                held = held > Integer.MAX_VALUE - i.amount ? Integer.MAX_VALUE : held + i.amount;
            }
        }
        requestedAmount = Math.min(requestedAmount, held);
        if (requestedAmount <= 0) {
            // An authentic client is shown a note as a desert pass (WorldEntry.safeItemId) and deposits it as one
            // (Bank.java:541-543).
            if (!p.profile.notedItems() && catalogId == 1030) {
                Items.questMessage(p, "Try using the note on the Banker instead.");
            }
            return;
        }
        Item depositItem = lastById(p, catalogId);
        if (depositItem == null) {
            return;
        }
        int addId = depositItem.id;
        int addAmount = requestedAmount;
        if (config.bank().wantCertDeposit() && Boolean.TRUE.equals(p.attributes.get("swap_cert"))) {
            addId = uncerted(addId);
            if (addId != depositItem.id) {
                addAmount *= 5;
            }
        }
        if (!bankCanHold(p, addId, addAmount)) {
            Items.message(p, "You don't have room for that in your bank");
            return;
        }
        if (!items.bankAdd(p, addId, addAmount, update)) {
            return;
        }
        ItemDef def = items.def(depositItem.id);
        if (def == null) {
            return;
        }
        removeFromInventory(p, depositItem, def, requestedAmount, update);
    }

    private static Item lastById(Player p, int id) {
        for (int i = p.inventory.size() - 1; i >= 0; i--) {
            if (p.inventory.get(i).id == id) {
                return p.inventory.get(i);
            }
        }
        return null;
    }

    /** {@code Bank.canHold} with {@code getRequiredSlots} (Bank.java:198-202, 269-289). */
    private boolean bankCanHold(Player p, int id, int amount) {
        int required = 1;
        for (Item b : p.bank) {
            if (b.id == id && b.amount != Integer.MAX_VALUE) {
                required = Integer.MAX_VALUE - b.amount < amount ? 1 : 0;
                break;
            }
        }
        return items.maxBankSize() - p.bank.size() >= required;
    }

    /**
     * {@code Bank.removeFromInventory} (Bank.java:633-651): the last slot first, a stack by the amount
     * asked, one item otherwise, on through the next last slot of the id.
     */
    private void removeFromInventory(Player p, Item item, ItemDef def, int requestedAmount, boolean update) {
        int slotAmount = 1;
        if (def.isStackable() || item.noted) {
            slotAmount = Math.min(requestedAmount, item.amount);
        }
        if (!removeFromSlot(p, item, slotAmount, update)) {
            return;
        }
        if (slotAmount < requestedAmount) {
            Item next = lastById(p, item.id);
            if (next == null) {
                throw new IllegalStateException("a deposit capped to what is held runs past the inventory's last item " + item.id);
            }
            removeFromInventory(p, next, def, requestedAmount - slotAmount, update);
        }
    }

    /** {@code Inventory.remove(item, true)} of {@code amount} from one slot's item (Inventory.java:234-341). */
    @CheckResult
    private boolean removeFromSlot(Player p, Item item, int amount, boolean update) {
        int index = p.inventory.indexOf(item);
        if (index < 0) {
            return false;
        }
        ItemDef def = items.def(item.id);
        if ((def.isStackable() || item.noted) && item.amount > amount) {
            item.setAmount(item.amount - amount);
            world.audit.moved(p, fastrsc.server.audit.AuditLog.INVENTORY, item.id, item.noted, -(long) amount);
            if (update) {
                items.sendInventoryUpdateItem(p, index);
            }
            return true;
        }
        if ((def.isStackable() || item.noted) && item.amount < amount) {
            throw new IllegalStateException("a removal of " + amount + " capped to the slot's amount exceeds the " + item.amount + " the slot holds");
        }
        items.inventoryRemoveWhole(p, item, update);
        return true;
    }

    /** {@code Bank.depositAllFromEquipment} (Bank.java:417-437): each worn slot to the bank, no sound. */
    private void depositAllFromEquipment(Player p) {
        for (int slot = 0; slot < Player.EQUIPMENT_SLOTS; slot++) {
            Item item = p.equipment[slot];
            if (item == null || item.id == -1) {
                continue;
            }
            if (!items.unequip(p, item, Items.Source.BANK, true, false)) {
                Items.message(p, "Failed to bank: " + items.def(item.id).name());
                return;
            }
        }
    }

    /** {@code BankHandler}'s preset save (BankHandler.java:135-171): copies, empty slots as nothing. */
    private void savePreset(Player p, int slot) {
        for (int k = 0; k < Player.INVENTORY_SIZE; k++) {
            if (k < p.inventory.size()) {
                Item i = p.inventory.get(k);
                p.presetInventory[slot][k] = new Item(i.id, i.amount, i.noted, false);
            } else {
                p.presetInventory[slot][k] = null;
            }
        }
        for (int k = 0; k < Player.EQUIPMENT_SLOTS; k++) {
            Item e = p.equipment[k];
            p.presetEquipment[slot][k] = e == null ? null : new Item(e.id, e.amount, false, false);
        }
    }

    /**
     * {@code BankPreset.attemptPresetLoadout} (BankPreset.java:97-209): the inventory into the bank, each
     * worn slot that differs swapped for the preset's piece, the preset's inventory withdrawn, all without
     * client updates; then the inventory, the equipment and its stats sent whole, the bank closed and a
     * save queued. A preset slot never saved is empty, as upstream's NOTHING items are.
     */
    private void loadPreset(Player p, int slot) {
        Item[] inventory = p.presetInventory[slot];
        Item[] equipment = p.presetEquipment[slot];
        int slotsNeeded = 0;
        for (int k = 0; k < Player.EQUIPMENT_SLOTS; k++) {
            Item held = p.equipment[k];
            if (held == null) {
                continue;
            }
            int needed = equipment[k] == null ? -1 : equipment[k].id;
            if (!items.hasEquipped(p, needed) && countInBank(p, held.id) == 0) {
                slotsNeeded++;
            }
        }
        // The deposit list keeps one entry per slot, a repeated id counted for space once (BankPreset.java:117-128).
        List<Integer> held = new ArrayList<>();
        for (int k = 0; k < Player.INVENTORY_SIZE && k < p.inventory.size(); k++) {
            int id = p.inventory.get(k).id;
            if (countInBank(p, id) == 0 && !held.contains(id)) {
                slotsNeeded++;
            }
            held.add(id);
        }
        if (slotsNeeded + p.bank.size() > items.maxBankSize()) {
            Items.message(p, "Not enough room in your bank to deposit your inventory.");
            return;
        }
        for (int id : held) {
            Item item = lastById(p, id);
            if (item != null) {
                deposit(p, item.id, item.amount, false);
            }
        }
        for (int k = 0; k < Player.EQUIPMENT_SLOTS; k++) {
            Item needed = equipment[k];
            Item worn = p.equipment[k];
            int neededId = needed == null ? -1 : needed.id;
            int heldId = worn == null ? -1 : worn.id;
            if (heldId == neededId) {
                continue;
            }
            if (worn != null && !items.unequip(p, worn, Items.Source.BANK, false, false)) {
                Items.message(p, "Could not deposit item: " + items.def(worn.id).name());
                return;
            }
            if (needed == null) {
                continue;
            }
            if (countInBank(p, neededId) == 0) {
                Items.message(p, "Could not withdraw item: " + items.def(neededId).name());
                continue;
            }
            // A preset equips what it can (BankPreset.java:180).
            var _ = items.equip(p, needed, Items.Source.BANK, false, false);
        }
        for (Item needed : inventory) {
            if (needed == null) {
                continue;
            }
            if (countInBank(p, needed.id) == 0) {
                Items.message(p, "Could not withdraw item: " + items.def(needed.id).name());
                continue;
            }
            withdraw(p, needed.id, needed.amount, needed.noted, false);
        }
        entry.sendInventory(p);
        entry.sendEquipment(p);
        entry.sendEquipmentStats(p);
        actions.resetBank(p);
        save.accept(p);
    }

    /** {@code Bank.countId} (Bank.java:210-223). */
    private static int countInBank(Player p, int id) {
        int n = 0;
        for (Item b : p.bank) {
            if (b.id == id) {
                if (b.amount > Integer.MAX_VALUE - n) {
                    return Integer.MAX_VALUE;
                }
                n += b.amount;
            }
        }
        return n;
    }

    /** {@code Bank.uncertedID} (Bank.java:653-710): a certificate's item, else the id itself. */
    private static int uncerted(int id) {
        return switch (id) {
            case 517 -> 151;
            case 518 -> 155;
            case 519 -> 153;
            case 520 -> 383;
            case 521 -> 152;
            case 528 -> 170;
            case 529 -> 171;
            case 530 -> 173;
            case 531 -> 384;
            case 532 -> 172;
            case 533 -> 373;
            case 534 -> 372;
            case 535 -> 370;
            case 536 -> 369;
            case 628 -> 555;
            case 629 -> 554;
            case 630 -> 546;
            case 631 -> 545;
            case 711 -> 635;
            case 712 -> 634;
            case 713 -> 633;
            case 1270 -> 814;
            case 1271 -> 220;
            case 1272 -> 483;
            case 1273 -> 486;
            case 1274 -> 495;
            case 1275 -> 492;
            default -> id;
        };
    }
}
