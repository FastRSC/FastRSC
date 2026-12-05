package fastrsc.server.market;

import fastrsc.server.CheckResult;
import fastrsc.server.model.player.Item;
import java.util.ArrayList;
import java.util.List;

/**
 * An operation's change to a player's containers made on copies of them, for the character row its transaction writes
 * before the engine changes the player: the same rules as {@code Items}' adds and removal, with none of their effects.
 * A world whose game thread waits for the store checks the engine's result against it ({@code Market}).
 */
final class AuctionRows {

    private AuctionRows() {}

    static List<Item> copy(List<Item> items) {
        List<Item> out = new ArrayList<>(items.size());
        for (Item i : items) {
            out.add(new Item(i.id, i.amount, i.noted, i.wielded));
        }
        return out;
    }

    /**
     * {@code Items.inventoryAdd} where the item fits (Inventory.java:85-224): onto the first stack of the id and notedness
     * with room, when stackable or noted, else a new slot; a stack it overfills is filled and the rest opens a second.
     */
    static void inventoryAdd(List<Item> inventory, boolean stackable, int id, int amount, boolean noted) {
        if (amount <= 0) {
            return;
        }
        Item stack = null;
        if (stackable || noted) {
            for (Item i : inventory) {
                if (i.id == id && i.noted == noted && i.amount != Integer.MAX_VALUE) {
                    stack = i;
                    break;
                }
            }
        }
        if (stack == null) {
            inventory.add(new Item(id, amount, noted, false));
        } else if (Integer.MAX_VALUE - stack.amount >= amount) {
            stack.setAmount(stack.amount + amount);
        } else {
            int rest = amount - (Integer.MAX_VALUE - stack.amount);
            stack.setAmount(Integer.MAX_VALUE);
            inventory.add(new Item(id, rest, noted, false));
        }
    }

    /**
     * {@code Items.bankAdd} (Bank.java:44-128): onto the first stack of the id with room, else a new slot while the bank
     * has one; a stack it overfills is filled and the rest opens a second whatever the bank's size. Whether it was added.
     */
    @CheckResult
    static boolean bankAdd(List<Item> bank, int maxBankSize, int id, int amount) {
        if (amount <= 0) {
            return false;
        }
        Item stack = null;
        for (Item b : bank) {
            if (b.id == id && b.amount != Integer.MAX_VALUE) {
                stack = b;
                break;
            }
        }
        if (stack == null) {
            if (bank.size() >= maxBankSize) {
                return false;
            }
            bank.add(new Item(id, amount, false, false));
        } else if (Integer.MAX_VALUE - stack.amount >= amount) {
            stack.setAmount(stack.amount + amount);
        } else {
            int rest = amount - (Integer.MAX_VALUE - stack.amount);
            stack.setAmount(Integer.MAX_VALUE);
            bank.add(new Item(id, rest, false, false));
        }
        return true;
    }

    /**
     * {@code Items.carriedRemove} of a stackable's unnoted {@code amount} from the inventory (CarriedItems.java:98-124,
     * Inventory.java:234-341): from the last slot of the id down through the earlier ones until it is met. Whether the
     * inventory held enough.
     */
    @CheckResult
    static boolean removeStackable(List<Item> inventory, int id, int amount) {
        long held = 0;
        int last = -1;
        for (int i = 0; i < inventory.size(); i++) {
            Item it = inventory.get(i);
            if (it.id == id && !it.noted) {
                held += it.amount;
                last = i;
            }
        }
        if (last < 0 || held < amount) {
            return false;
        }
        int left = amount;
        for (int i = last; i >= 0 && left > 0; i--) {
            Item at = inventory.get(i);
            if (at.id != id || at.noted) {
                continue;
            }
            if (at.amount > left) {
                at.setAmount(at.amount - left);
                left = 0;
            } else {
                left -= at.amount;
                inventory.remove(i);
            }
        }
        return true;
    }

    /** Whether two containers hold the same items in the same slots. */
    static boolean same(List<Item> a, List<Item> b) {
        if (a.size() != b.size()) {
            return false;
        }
        for (int i = 0; i < a.size(); i++) {
            Item x = a.get(i);
            Item y = b.get(i);
            if (x.id != y.id || x.amount != y.amount || x.noted != y.noted) {
                return false;
            }
        }
        return true;
    }
}
