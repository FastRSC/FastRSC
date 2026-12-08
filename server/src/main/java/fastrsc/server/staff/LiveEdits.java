package fastrsc.server.staff;

import fastrsc.server.audit.AuditLog;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.persist.CharacterRow;
import fastrsc.server.player.Items;
import fastrsc.server.protocol.Inbound;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.social.StaffOrder;
import java.util.ArrayList;
import java.util.List;

/**
 * A staff edit from the website made to a player in this world (docs/staff-edits.md §4), at a tick boundary, through the
 * paths the staff commands take: the containers' adds and removes, {@code ::setstat}'s levels, {@code ::teleport}'s move,
 * {@code ::setquest}'s stage, the cache, {@code ::fatigue}'s fatigue; the player told what the command tells it. An
 * open interface never refuses an item edit: an offer screen is declined and the bank or a shop closed as the player's
 * own click would, then the edit made; only a staked item during a duel's fight is refused. Each edit is whole or
 * refused: nothing is taken unless its destination has room, and nothing ever lands on the ground but a drop; a batch
 * is made whole or refused whole, at one tick boundary, a deliberate deviation (design §2, D-staff-edits).
 */
public final class LiveEdits {

    /** {@code ServerConfiguration.MESSAGE_PREFIX} (ServerConfiguration.java:34). */
    static final String PREFIX = "@gre@System message:@whi@ ";
    private static final int PRAYER = 5;

    private final GameWorld world;
    private final Items items;
    private final fastrsc.server.player.Packets packets;
    private final fastrsc.server.action.Actions actions;

    public LiveEdits(GameWorld world, fastrsc.server.player.Packets packets, fastrsc.server.action.Actions actions) {
        this.world = world;
        this.items = packets.items();
        this.packets = packets;
        this.actions = actions;
    }

    /** What an edit did: what it read and left (JSON objects) and its line; or why it was refused. */
    public record Made(String before, String after, String line, String refused) {

        static Made refused(String why) {
            return new Made(null, null, null, why);
        }
    }

    /** {@code o}'s edit made to {@code p}, which holds the session it was posted to. */
    public Made apply(Player p, StaffOrder.CharacterEdit o) {
        StaffEdit e = o.edit();
        // The group the edit was posted with: the website's, from the issuer's stored rank and ban under the locks of the
        // post's transaction. This world keeps no view of users' ranks or bans to check them again; it checks the group
        // against its own rules, and the commands' rank test (Moderator.java:1289, SuperModerator.java:185, Admins.java:3263)
        // against the player in play.
        String no = StaffEdit.notAllowed(world.staffRules, o.issuerName(), o.issuerGroup(), e);
        if (no == null) {
            no = StaffEdit.outranked(o.issuerGroup(), o.own(), p.groupId);
        }
        if (no != null) {
            return Made.refused(no);
        }
        Object scope = world.audit.scope;
        world.audit.scope = AuditLog.STAFF;
        try {
            if (e instanceof StaffEdit.Batch b) {
                return batch(p, b);
            }
            List<String> closed = new ArrayList<>();
            if (e.items()) {
                String refused = itemRefusal(p, e);
                if (refused != null) {
                    return Made.refused(refused);
                }
                close(p, closed);
            }
            Made m = one(p, e);
            if (closed.isEmpty()) {
                return m;
            }
            String first = String.join(", ", closed);
            return m.refused() != null ? new Made(null, null, null, first + "; " + m.refused())
                    : new Made(m.before(), m.after(), first + "; " + m.line(), null);
        } finally {
            world.audit.scope = scope;
        }
    }

    /** The one edit made, through its command's path. */
    private Made one(Player p, StaffEdit e) {
        return switch (e) {
            case StaffEdit.Remove x -> remove(p, x);
            case StaffEdit.Spawn x -> spawn(p, x);
            case StaffEdit.Move x -> move(p, x);
            case StaffEdit.Drop x -> drop(p, x);
            case StaffEdit.Stat x -> stat(p, x);
            case StaffEdit.Experience x -> experience(p, x);
            case StaffEdit.Location x -> location(p, x);
            case StaffEdit.Quest x -> quest(p, x);
            case StaffEdit.Cache x -> cache(p, x);
            case StaffEdit.Fatigue x -> fatigue(p, x);
            case StaffEdit.Equip x -> equip(p, x);
            case StaffEdit.Unequip x -> unequip(p, x);
            case StaffEdit.Batch _ -> throw new IllegalArgumentException("a batch holds no batch");
        };
    }

    /** Why an item edit is refused before anything is closed for it: a slot of an equipment tab the realm lacks, a stake. */
    private String itemRefusal(Player p, StaffEdit e) {
        if (!world.config.custom().wantEquipmentTab() && (e instanceof StaffEdit.Remove r && r.from() == StaffEdit.Box.EQUIPMENT
                || e instanceof StaffEdit.Unequip u && u.from() == StaffEdit.Box.EQUIPMENT)) {
            return "this realm has no equipment tab";
        }
        return staked(p, e);
    }

    /** Whether a batch is being made: its edits leave the equipment's level check to its end. */
    private boolean inBatch;

    /**
     * The batch made whole, in one go: refused before anything is made where any edit would be. Each edit is tried first,
     * in order, on the player as a row ({@link StoredEdits}, {@code playing}), each on what the ones before it left, after
     * what only play refuses (a slot of a missing tab, a stake, a busy player's equip); then the interfaces an item edit
     * acts behind are closed, and each made through its command's path. The levels' equipment check runs once, at the end.
     * An edit refused in play that the row let through is the rules and the engine disagreeing: thrown, a programming bug.
     */
    private Made batch(Player p, StaffEdit.Batch b) {
        List<StaffEdit> edits = b.edits();
        boolean moved = false;
        for (int i = 0; i < edits.size(); i++) {
            StaffEdit e = edits.get(i);
            String no = e.items() ? itemRefusal(p, e) : null;
            if (no == null && (e instanceof StaffEdit.Equip || e instanceof StaffEdit.Unequip)) {
                no = passCheck(p);
                // A teleport before it ends the fight that lets a busy player's equip through.
                if (no == null && moved && p.busy) {
                    no = "the player is busy";
                }
            }
            moved |= e instanceof StaffEdit.Location;
            if (no != null) {
                return Made.refused(StoredEdits.numbered(i, no));
            }
        }
        boolean uncapped = world.uncappedExperience;
        StoredEdits rules = new StoredEdits(world.image.definitions(), items.maxBankSize(), world.config.game().restrictItemId(),
                world.config.game().playerLevelLimit(), uncapped, StoredEdits.experienceCap(world.config, uncapped),
                world.config.game().wantFatigue(), !world.config.custom().wantOpenpkPoints(), world.skills.names(), items.wield(),
                p.profile.maxItemId(), true);
        StoredEdits.Result tried = rules.apply(row(p), b);
        if (!tried.applied()) {
            return Made.refused(tried.refused());
        }
        List<String> closed = new ArrayList<>();
        if (b.items()) {
            close(p, closed);
        }
        List<String> before = new ArrayList<>();
        List<String> after = new ArrayList<>();
        List<String> lines = new ArrayList<>();
        boolean levels = false;
        inBatch = true;
        try {
            for (int i = 0; i < edits.size(); i++) {
                Made m = one(p, edits.get(i));
                if (m.refused() != null) {
                    throw new IllegalStateException("edit " + (i + 1) + " of a batch the rules let through was refused: " + m.refused());
                }
                before.add(m.before());
                after.add(m.after());
                lines.add(m.line());
                levels |= edits.get(i) instanceof StaffEdit.Stat || edits.get(i) instanceof StaffEdit.Experience;
            }
        } finally {
            inBatch = false;
        }
        if (levels) {
            world.checkEquipment.accept(p);
        }
        String line = (closed.isEmpty() ? "" : String.join(", ", closed) + "\n") + String.join("\n", lines);
        return new Made(StaffEdit.array(before), StaffEdit.array(after), line, null);
    }

    /** The player as the rules of a stored row read it: its containers, levels, tile, quests, cache, fatigue and look. */
    private static CharacterRow row(Player p) {
        List<CharacterRow.Slot> inventory = new ArrayList<>();
        for (int i = 0; i < p.inventory.size(); i++) {
            Item it = p.inventory.get(i);
            inventory.add(new CharacterRow.Slot(i, it.id, it.amount, it.noted, it.wielded));
        }
        List<CharacterRow.Slot> equipment = new ArrayList<>();
        for (int i = 0; i < p.equipment.length; i++) {
            Item it = p.equipment[i];
            if (it != null) {
                equipment.add(new CharacterRow.Slot(i, it.id, it.amount, it.noted, true));
            }
        }
        List<CharacterRow.Slot> bank = new ArrayList<>();
        for (int i = 0; i < p.bank.size(); i++) {
            Item it = p.bank.get(i);
            bank.add(new CharacterRow.Slot(i, it.id, it.amount, it.noted, false));
        }
        return new CharacterRow(p.databaseId, p.username, "", p.groupId, p.x, p.y, 0, 0, "", p.fatigue, p.combatStyle, p.questPoints,
                p.level.clone(), p.maxLevel.clone(), p.xp.clone(), inventory, equipment, bank, new java.util.TreeMap<>(p.cache),
                new java.util.TreeMap<>(p.quests), java.util.Map.of(), new CharacterRow.Appearance(p.hairColour, p.topColour, p.trouserColour,
                        p.skinColour, p.headSprite, p.bodySprite, p.male), null, null,
                new CharacterRow.IronMan(p.ironMan, p.ironManRestriction, p.ironManHcDeath), List.of(), List.of(), null, p.expCaps.clone(),
                p.accountVersion, 0);
    }

    /**
     * Why an item edit is refused during a duel's fight: it takes away, puts on or takes off an item of an id staked, which
     * the fight's end hands over; null otherwise.
     */
    private static String staked(Player p, StaffEdit e) {
        if (!p.duel.dueling()) {
            return null;
        }
        int taken = switch (e) {
            case StaffEdit.Remove x when x.from() != StaffEdit.Box.BANK -> x.item();
            case StaffEdit.Move x when x.from() != StaffEdit.Box.BANK -> x.item();
            case StaffEdit.Drop x -> x.item();
            case StaffEdit.Equip x -> x.item();
            case StaffEdit.Unequip x -> x.item();
            default -> -1;
        };
        return taken >= 0 && p.duel.countOffered(taken) > 0 ? "the item is staked in a duel being fought" : null;
    }

    /**
     * The interfaces an item edit would act behind, closed as the player's own click closes them: a trade's or a duel's
     * offer screens declined ({@code PLAYER_DECLINED_TRADE}, {@code DUEL_DECLINED}), each side's offer back in its
     * inventory as it never left it; the bank closed ({@code BANK_CLOSE}); a shop closed ({@code SHOP_CLOSE}).
     */
    private void close(Player p, List<String> closed) {
        if (p.trade.active || p.trade.recipient != null) {
            boolean open = p.trade.active;
            packets.handle(p, new Inbound.PlayerTrade(Inbound.Op.PLAYER_DECLINED_TRADE, -1, 0, null, null, null, 0));
            if (p.trade.active || p.trade.recipient != null) {
                p.trade.resetAll();
            }
            if (open) {
                closed.add("declined the trade");
            }
        }
        if (!p.duel.dueling() && (p.duel.active || p.duel.recipient != null)) {
            boolean open = p.duel.active;
            packets.handle(p, new Inbound.PlayerDuel(Inbound.Op.DUEL_DECLINED, -1, 0, null, null, null, 0, 0, 0, 0));
            if (p.duel.active || p.duel.recipient != null) {
                p.duel.resetAll();
            }
            if (open) {
                closed.add("declined the duel");
            }
        }
        if (p.accessingBank) {
            actions.resetBank(p);
            closed.add("closed the bank");
        }
        if (p.shop != null) {
            actions.resetShop(p);
            closed.add("closed the shop");
        }
    }

    // ---- items ----

    /** The item in the slot named, if it still holds what the page saw; else null. */
    private static Item holding(Player p, StaffEdit.Box box, int slot, int item, boolean noted, int expected) {
        Item at = switch (box) {
            case INVENTORY -> slot < p.inventory.size() ? p.inventory.get(slot) : null;
            case BANK -> slot < p.bank.size() ? p.bank.get(slot) : null;
            case EQUIPMENT -> slot < p.equipment.length ? p.equipment[slot] : null;
        };
        return at != null && at.id == item && at.noted == noted && at.amount == expected ? at : null;
    }

    private static String gone(StaffEdit.Box box) {
        return "the " + box.key() + " slot no longer holds what the page showed";
    }

    private String name(int id) {
        var d = items.def(id);
        return d == null ? "item " + id : d.name();
    }

    private String counts(Player p, int id) {
        return new StaffEdit.Json().i("inventory", count(p.inventory, id)).i("bank", count(p.bank, id))
                .i("equipment", count(java.util.Arrays.asList(p.equipment), id)).done();
    }

    private static long count(List<Item> l, int id) {
        long n = 0;
        for (Item i : l) {
            if (i != null && i.id == id) {
                n += i.amount;
            }
        }
        return n;
    }

    /** {@code amount} of the slot's item taken: through the container's own remove. */
    private void take(Player p, StaffEdit.Box box, int slot, Item it, int amount) {
        switch (box) {
            case INVENTORY -> items.removeInventoryItem(p, it, amount);
            case BANK -> items.bankRemoveAt(p, slot, amount, false);
            case EQUIPMENT -> {
                if (items.equipmentRemove(p, it, amount, true) == -1) {
                    throw new IllegalStateException("the worn item checked just now could not be taken off");
                }
                items.sendEquipmentSlot(p, slot);
                p.appearanceChanged = true;
            }
        }
    }

    /**
     * Why {@code to} does not take {@code amount} of the item: none a container may be given ({@link Items#known}), or no
     * room ({@link Items#inventoryTakes}, {@link Items#bankTakes}); null when it does.
     */
    private String room(Player p, StaffEdit.Box to, int id, int amount, boolean noted) {
        if (!Items.known(items.def(id), id, world.config.game().restrictItemId(), p.profile.maxItemId())) {
            return StoredEdits.UNKNOWN_ITEM;
        }
        boolean fits = to == StaffEdit.Box.INVENTORY ? items.inventoryTakes(p, id, amount, noted) : items.bankTakes(p, id);
        return fits ? null : "the " + to.key() + " has no room for it";
    }

    /** {@code amount} of the item put in {@code to}, which {@link #room} found room in: one at a time where it does not stack. */
    private void put(Player p, StaffEdit.Box to, int id, int amount, boolean noted) {
        if (to == StaffEdit.Box.BANK) {
            if (!items.bankAdd(p, id, amount, false)) {
                throw new IllegalStateException("the bank refused an item it had room for");
            }
            return;
        }
        boolean stacks = noted || items.def(id).isStackable();
        for (int k = 0; k < (stacks ? 1 : amount); k++) {
            if (!items.inventoryAdd(p, id, stacks ? amount : 1, noted, true)) {
                throw new IllegalStateException("the inventory refused an item it had room for");
            }
        }
    }

    private Made remove(Player p, StaffEdit.Remove x) {
        Item it = holding(p, x.from(), x.slot(), x.item(), x.noted(), x.expected());
        if (it == null) {
            return Made.refused(gone(x.from()));
        }
        String before = counts(p, x.item());
        take(p, x.from(), x.slot(), it, x.amount());
        tell(p, switch (x.from()) {
            case INVENTORY -> "Your inventory has had items removed by an admin";
            case BANK -> "Your bank has had items removed by an admin";
            case EQUIPMENT -> "Your items have been modified by an admin";
        });
        return new Made(before, counts(p, x.item()), "removed " + x.amount() + " " + name(x.item()) + " from the " + x.from().key(), null);
    }

    private Made spawn(Player p, StaffEdit.Spawn x) {
        if (x.noted() && items.def(x.item()) != null && !fastrsc.server.player.Items.noteable(items.def(x.item()))) {
            return Made.refused(name(x.item()) + " has no note");
        }
        String room = room(p, x.to(), x.item(), x.amount(), x.noted());
        if (room != null) {
            return Made.refused(room);
        }
        String before = counts(p, x.item());
        put(p, x.to(), x.item(), x.amount(), x.noted());
        tell(p, x.to() == StaffEdit.Box.INVENTORY ? "A staff member has given you " + x.amount() + " " + name(x.item())
                : "A staff member has added to your bank " + x.amount() + " " + name(x.item()));
        return new Made(before, counts(p, x.item()), "made " + x.amount() + " " + name(x.item()) + " in the " + x.to().key(), null);
    }

    private Made move(Player p, StaffEdit.Move x) {
        Item it = holding(p, x.from(), x.slot(), x.item(), x.noted(), x.expected());
        if (it == null) {
            return Made.refused(gone(x.from()));
        }
        // Source and destination differ, so the slot the take frees is never the room the put needs: checked first,
        // nothing is taken that cannot be put. A withdrawal from the bank is never noted.
        String room = room(p, x.to(), x.item(), x.amount(), false);
        if (room != null) {
            return Made.refused(room);
        }
        String before = counts(p, x.item());
        take(p, x.from(), x.slot(), it, x.amount());
        put(p, x.to(), x.item(), x.amount(), false);
        tell(p, "Your items have been modified by an admin");
        return new Made(before, counts(p, x.item()),
                "moved " + x.amount() + " " + name(x.item()) + " from the " + x.from().key() + " to the " + x.to().key(), null);
    }

    private Made drop(Player p, StaffEdit.Drop x) {
        Item it = holding(p, StaffEdit.Box.INVENTORY, x.slot(), x.item(), x.noted(), x.expected());
        if (it == null) {
            return Made.refused(gone(StaffEdit.Box.INVENTORY));
        }
        String before = counts(p, x.item());
        items.removeInventoryItem(p, it, x.amount());
        // The player's own, on its tile, for as long as a drop of its own lies there (DropObject.java:86).
        world.left(world.dropItem(x.item(), x.amount(), x.noted(), p, p.x, p.y, false, 300), p, AuditLog.STAFF);
        tell(p, "Your items have been modified by an admin");
        String after = counts(p, x.item());
        after = after.substring(0, after.length() - 1) + ",\"ground\":" + x.amount() + "}";
        return new Made(before, after, "dropped " + x.amount() + " " + name(x.item()) + " at (" + p.x + ", " + p.y + ")", null);
    }

    /**
     * The inventory slot's item put on through the game's own wield, {@code Default.onWearObj}'s, and so its sound,
     * stats, slot, appearance and inventory as a player's own equip sends them. Refused first, whole, for anything the
     * player's equip would refuse or the wield would let fall ({@link fastrsc.server.player.Wield#staffRefusal}); a forced
     * equip passes the quest requirements only, a deliberate deviation (design §2, D-staff-edits).
     */
    private Made equip(Player p, StaffEdit.Equip x) {
        Item it = holding(p, StaffEdit.Box.INVENTORY, x.slot(), x.item(), x.noted(), x.expected());
        if (it == null) {
            return Made.refused(gone(StaffEdit.Box.INVENTORY));
        }
        String pass = passCheck(p);
        if (pass != null) {
            return Made.refused(pass);
        }
        var wield = items.wield();
        List<fastrsc.server.player.Wield.Held> inv = new ArrayList<>(p.inventory.size());
        for (int i = 0; i < p.inventory.size(); i++) {
            Item h = p.inventory.get(i);
            inv.add(new fastrsc.server.player.Wield.Held(h.id, h.amount, h.noted, h.wielded));
        }
        int[] wornAmount = new int[p.equipment.length];
        for (int s = 0; s < wornAmount.length; s++) {
            wornAmount[s] = p.equipment[s] == null ? 0 : p.equipment[s].amount;
        }
        String no = wield.staffRefusal(items.wearer(p), inv, Items.wornIds(p), wornAmount, x.slot(), x.force(),
                id -> Items.known(items.def(id), id, world.config.game().restrictItemId(), p.profile.maxItemId()));
        if (no != null) {
            return Made.refused(no);
        }
        int on = wield.putOn(x.item(), p.male);
        var moves = wield.equipMoves(p.male, inv, Items.wornIds(p), x.slot());
        String before = StoredEdits.movedCounts(moves, counter(p));
        if (!items.equip(p, it, fastrsc.server.player.Items.Source.INVENTORY, true, true, x.force())) {
            throw new IllegalStateException("the wield refused an equip its rules let through");
        }
        tell(p, "Your items have been modified by an admin");
        return new Made(before, StoredEdits.movedCounts(moves, counter(p)), "equipped " + name(on) + (x.force() ? ", forced" : ""), null);
    }

    /**
     * {@code ItemEquip.passCheck} (ItemEquip.java:84-93), which the equip and unequip packets both pass: the packet dropped
     * while the player is busy out of combat, refused with its line in a duel without weapons; null when it passes.
     */
    private static String passCheck(Player p) {
        if (p.busy && !p.inCombat()) {
            return "the player is busy";
        }
        if (p.duel.active && p.duel.options[fastrsc.server.model.player.Duel.NO_WEAPONS]) {
            return "No extra items may be worn during this duel!";
        }
        return null;
    }

    /**
     * The worn item taken off through the game's own unwield, {@code Default.onRemoveObj}'s: whole, the equipment tab's into
     * the inventory as the chain body a top comes off as, an inventory item unwielded in place; its sound, stats, slot,
     * appearance and inventory as a player's own unequip sends them. Refused first, whole, for anything the player's
     * unequip would refuse or hand to a quest's scene, or the add would let fall ({@link fastrsc.server.player.Wield#staffUnequipRefusal}).
     */
    private Made unequip(Player p, StaffEdit.Unequip x) {
        Item it = holding(p, x.from(), x.slot(), x.item(), x.noted(), x.expected());
        if (it == null) {
            return Made.refused(gone(x.from()));
        }
        String pass = passCheck(p);
        if (pass != null) {
            return Made.refused(pass);
        }
        var wield = items.wield();
        boolean fromTab = x.from() == StaffEdit.Box.EQUIPMENT;
        String no = wield.staffUnequipRefusal(items.wearer(p), fromTab, new fastrsc.server.player.Wield.Held(it.id, it.amount, it.noted, it.wielded),
                p.inventory.size(), id -> Items.known(items.def(id), id, world.config.game().restrictItemId(), p.profile.maxItemId()), p.x, p.y);
        if (no != null) {
            return Made.refused(no);
        }
        var moves = wield.unequipMoves(x.item());
        String before = StoredEdits.movedCounts(moves, counter(p));
        if (!items.unequip(p, it, fromTab ? Items.Source.EQUIPMENT : Items.Source.INVENTORY, true, true)) {
            throw new IllegalStateException("the unwield refused an unequip its rules let through");
        }
        tell(p, "Your items have been modified by an admin");
        return new Made(before, StoredEdits.movedCounts(moves, counter(p)), "unequipped " + name(x.item()), null);
    }

    /** How much of an id the player holds in a container, as {@link StoredEdits#movedCounts} reads it. */
    private static StoredEdits.Counter counter(Player p) {
        return (box, id) -> {
            long n = 0;
            List<Item> l = switch (box) {
                case "inventory", "worn" -> p.inventory;
                case "bank" -> p.bank;
                default -> java.util.Arrays.asList(p.equipment);
            };
            for (Item i : l) {
                if (i != null && i.id == id && (!box.equals("inventory") || !i.wielded) && (!box.equals("worn") || i.wielded)) {
                    n += i.amount;
                }
            }
            return n;
        };
    }

    // ---- the rest ----

    private Made stat(Player p, StaffEdit.Stat x) {
        int s = x.skill();
        if (s >= p.level.length || s >= world.skills.count()) {
            return Made.refused("no such skill on this realm");
        }
        int max = Math.clamp(x.max(), 1, world.config.game().playerLevelLimit());
        String before = new StaffEdit.Json().i("current", p.level[s]).i("max", p.maxLevel[s]).i("xp", p.xp[s]).done();
        String name = world.skills.names().get(s);
        if (max != p.maxLevel[s]) {
            // Skills.setLevelTo (Skills.java:368-381), as ::setstat sets it; the save that carries the edit stores it.
            p.xp[s] = fastrsc.server.player.Xp.fromInt(world.uncappedExperience, fastrsc.server.login.SkillTable.experienceForLevel(max));
            p.maxLevel[s] = max;
            p.level[s] = max;
            tell(p, "Your " + name + " has been set to level " + max + " by a staff member");
        }
        if (x.current() != p.level[s]) {
            // Skills.setLevel (Skills.java:106-122), as ::setcurstat sets it.
            p.level[s] = x.current();
            if (s != PRAYER && s != fastrsc.server.login.SkillTable.HITS && p.statRestore != null) {
                p.statRestore.tryResyncStat();
            }
            tell(p, "Your effective " + name + " level has been set to " + x.current() + " by a staff member");
        }
        if (!inBatch) {
            world.checkEquipment.accept(p);
        }
        p.send(items.entry().stats(p));
        String after = new StaffEdit.Json().i("current", p.level[s]).i("max", p.maxLevel[s]).i("xp", p.xp[s]).done();
        return new Made(before, after, "set " + name + " to " + p.level[s] + "/" + p.maxLevel[s], null);
    }

    /**
     * {@code Skills.setExperience} (Skills.java:132-151), as {@code ::setxp} sets it: both levels moved by what the maximum
     * moves; the save that carries the edit stores the maximum. The command tells the player nothing (Admins.java:3283).
     */
    private Made experience(Player p, StaffEdit.Experience x) {
        int s = x.skill();
        if (s >= p.level.length || s >= world.skills.count()) {
            return Made.refused("no such skill on this realm");
        }
        Long set = StoredEdits.experienceSet(world.uncappedExperience, StoredEdits.experienceCap(world.config, world.uncappedExperience), x.xp());
        if (set == null) {
            return Made.refused(StoredEdits.experienceRefusal());
        }
        String before = StoredEdits.skillJson(p.level[s], p.maxLevel[s], p.xp[s]);
        p.xp[s] = set;
        int moved = fastrsc.server.login.SkillTable.levelForExperience(set, world.config.game().playerLevelLimit()) - p.maxLevel[s];
        if (moved != 0) {
            // The prayer drain's count is kept, a deliberate deviation (design §2, U200).
            p.level[s] += moved;
            p.maxLevel[s] += moved;
            p.appearanceChanged = true;
        }
        if (!inBatch) {
            world.checkEquipment.accept(p);
        }
        p.send(items.entry().stats(p));
        return new Made(before, StoredEdits.skillJson(p.level[s], p.maxLevel[s], p.xp[s]),
                StoredEdits.experienceLine(world.skills.names().get(s), p.xp[s], p.level[s], p.maxLevel[s]), null);
    }

    private Made location(Player p, StaffEdit.Location x) {
        if (!fastrsc.world.map.WorldArea.withinWorld(x.x(), x.y())) {
            return Made.refused("Invalid coordinates");
        }
        int fromX = p.x;
        int fromY = p.y;
        new fastrsc.server.player.Walking(world).teleport(p, x.x(), x.y(), true);
        actions.following.reset(p, true);
        String from = "(" + fromX + ", " + fromY + ")";
        String to = "(" + p.x + ", " + p.y + ")";
        if (p.x != fromX || p.y != fromY) {
            tell(p, "You have been teleported to " + to + " from " + from);
        }
        return new Made(StoredEdits.tile(fromX, fromY), StoredEdits.tile(p.x, p.y), "moved to " + to + " from " + from, null);
    }

    private Made quest(Player p, StaffEdit.Quest x) {
        if (world.config.custom().wantOpenpkPoints()) {
            return Made.refused("this realm keeps no quest stages");
        }
        Integer was = p.quests.get(x.quest());
        // Player.updateQuestStage (Player.java:2851-2857): the stage and its packet; quest points as they are.
        p.setQuestStage(x.quest(), x.stage());
        items.entry().sendQuestInfo(p, x.quest(), x.stage());
        tell(p, "A staff member has changed your quest stage for QuestID " + x.quest() + " to stage " + x.stage());
        return new Made(StoredEdits.stage(was), StoredEdits.stage(x.stage()), "set quest " + x.quest() + " to stage " + x.stage(), null);
    }

    private Made cache(Player p, StaffEdit.Cache x) {
        String no = StoredEdits.cacheRefusal(x.key());
        if (no != null) {
            return Made.refused(no);
        }
        Object was = p.cache.get(x.key());
        if (x.value() == null) {
            if (was == null) {
                return Made.refused("no cache key " + x.key());
            }
            p.cache.remove(x.key());
        } else {
            p.cache.put(x.key(), x.typed());
        }
        return new Made(StoredEdits.cacheValue(was), StoredEdits.cacheValue(x.value() == null ? null : x.typed()),
                x.value() == null ? "removed cache key " + x.key() : "set cache key " + x.key() + " to " + x.value(), null);
    }

    private Made fatigue(Player p, StaffEdit.Fatigue x) {
        if (!world.config.game().wantFatigue()) {
            return Made.refused("this realm has no fatigue");
        }
        int was = p.fatigue;
        // Player.setFatigue (Player.java:1286-1293), as ::fatigue sets it (Moderator.java:1306).
        p.fatigue = x.percent() * 1500;
        p.send(new Outbound.Fatigue(p.fatigue));
        tell(p, "Your fatigue has been set to " + x.percent() + "% by a staff member");
        return new Made(StoredEdits.fatigueJson(was), StoredEdits.fatigueJson(p.fatigue), "set fatigue to " + x.percent() + "%", null);
    }

    private static void tell(Player p, String line) {
        p.send(new Outbound.ServerMessage(0, 0, PREFIX + line));
    }
}
