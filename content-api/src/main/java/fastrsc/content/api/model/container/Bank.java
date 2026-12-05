package fastrsc.content.api.model.container;

import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.server.CheckResult;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.runtime.Script;

import static fastrsc.content.api.plugins.Functions.validatebankpin;
import java.util.List;

/** Upstream's {@code Bank} (model/container/Bank.java), over the engine player's bank. */
public class Bank {

    private final Player player;

    public Bank(Player player) {
        this.player = player;
    }

    /** Bank.java:42. */
    @CheckResult
    public boolean add(Item itemToAdd) {
        return add(itemToAdd, true);
    }

    /**
     * Bank.java:44-134: none for a player not in the world; else onto the first stack of the id with room,
     * or a new one, the engine's ({@code Items.bankAdd}).
     */
    @CheckResult
    public boolean add(Item itemToAdd, boolean updateClient) {
        if (player.getWorld().getPlayer(player.getUsernameHash()) == null) {
            return false;
        }
        return player.getWorld().handlers().items().bankAdd(player.engine(), itemToAdd.getCatalogId(), itemToAdd.getAmount(), updateClient);
    }

    /** Bank.java:136-138. */
    @CheckResult
    public boolean remove(Item item) {
        return remove(item, true);
    }

    /** Bank.java:140-142. */
    @CheckResult
    public boolean remove(Item item, boolean updateClient) {
        return remove(item.getCatalogId(), item.getAmount(), updateClient);
    }

    /**
     * Bank.java:148-182: none for a player not in the world; else from the last stack of the id, the engine's
     * ({@code Items.bankRemove}). Upstream takes at most what that stack holds and answers true, and its callers, which
     * count every stack (Bankers.java:366-368, Certer.java:295-296), give the whole amount; a bank holds a second stack
     * once the first is full at 2^31-1. Here the rest is taken from the stacks before it,
     * a deliberate deviation (design §2, U181).
     */
    @CheckResult
    public boolean remove(int catalogID, int amount, boolean updateClient) {
        if (player.getWorld().getPlayer(player.getUsernameHash()) == null) {
            return false;
        }
        List<fastrsc.server.model.player.Item> bank = player.engine().bank;
        boolean took = false;
        for (int left = amount, i = bank.size() - 1; left > 0 && i >= 0; i--) {
            fastrsc.server.model.player.Item stack = bank.get(i);
            if (stack.id != catalogID) {
                continue;
            }
            int take = Math.min(left, stack.amount);
            var _ = player.getWorld().handlers().items().bankRemove(player.engine(), catalogID, take, updateClient);
            took = true;
            left -= take;
        }
        return took;
    }

    /** Bank.java:204-208: {@code list.contains}, by {@code Item.equals}; the bank holds no null. */
    public boolean contains(Item i) {
        if (i == null) {
            return false;
        }
        for (fastrsc.server.model.player.Item b : player.engine().bank) {
            if (i.equals(Item.of(player.getWorld(), b))) {
                return true;
            }
        }
        return false;
    }

    /** Bank.java:210-223: the amounts of the id summed, capped at the int range. */
    public int countId(int catalogID) {
        int ret = 0;
        for (fastrsc.server.model.player.Item i : player.engine().bank) {
            if (i.id == catalogID) {
                if (i.amount > Integer.MAX_VALUE - ret) {
                    return Integer.MAX_VALUE;
                }
                ret += i.amount;
            }
        }
        return ret;
    }

    /** Bank.java:231-238: the slot's item, or null off the end. */
    public Item get(int index) {
        List<fastrsc.server.model.player.Item> list = player.engine().bank;
        if (index < 0 || index >= list.size()) {
            return null;
        }
        return Item.of(player.getWorld(), list.get(index));
    }

    /**
     * Bank.java:262-267: the bank's own list, which callers read and lock on. A live view over the engine's bank, so a
     * read after a change sees it, as a read of upstream's list does; content never writes through it.
     */
    public List<Item> getItems() {
        if (items == null) {
            items = new java.util.AbstractList<>() {
                @Override
                public Item get(int index) {
                    return Item.of(player.getWorld(), player.engine().bank.get(index));
                }

                @Override
                public int size() {
                    return player.engine().bank.size();
                }
            };
        }
        return items;
    }

    private List<Item> items;

    /** Bank.java:291-300. */
    public boolean hasItemId(int id) {
        for (fastrsc.server.model.player.Item i : player.engine().bank) {
            if (i.id == id) {
                return true;
            }
        }
        return false;
    }

    /** Bank.java:308-312. */
    public int size() {
        return player.engine().bank.size();
    }

    /** Bank.java:718-736: the bank opened where a banker, a chest or {@code ::b} offers it. */
    public void quickFeature(Script script, Npc npc, Player player, boolean auction) {
        // IronmanMode.Ultimate (IronmanMode.java:6).
        if (player.isIronMan(2)) {
            player.message("As an Ultimate Ironman, you cannot use the bank.");
            return;
        }

        if (validatebankpin(script, player, npc)) {
            if (auction) {
                player.getWorld().getMarket().addPlayerCollectItemsTask(player);
            } else {
                if (player.getConfig().BATCH_PROGRESSION && player.getBatchProgressBar()) {
                    player.message("Please finish what you're doing to access your bank.");
                    return;
                }
                player.setAccessingBank(true);
                ActionSender.showBank(player);
            }
        }
    }

    /** Bank.java:144-146. */
    @CheckResult
    public boolean remove(int catalogID, int amount) {
        return remove(catalogID, amount, true);
    }

    /** Bank.java:198-202: the world's bank size ({@code World.maxBankSize}, the engine's) less the slots held. */
    public boolean canHold(Item item) {
        return (player.getWorld().handlers().items().maxBankSize() - size()) >= getRequiredSlots(item);
    }

    /**
     * Bank.java:269-289: none where the first stack of the id has room for all of it, one where it has not
     * or there is none; a full stack is passed over.
     */
    public int getRequiredSlots(Item item) {
        for (fastrsc.server.model.player.Item bankItem : player.engine().bank) {
            if (bankItem.id != item.getCatalogId()) {
                continue;
            }
            if (bankItem.amount == Integer.MAX_VALUE) {
                continue;
            }
            int remainingSize = Integer.MAX_VALUE - bankItem.amount;
            return remainingSize < item.getAmount() ? 1 : 0;
        }
        return 1;
    }
}
