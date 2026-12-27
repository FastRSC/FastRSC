package fastrsc.server.staff;

import fastrsc.server.persist.CharacterRow;
import fastrsc.server.persist.CharacterStore;
import fastrsc.world.defs.Definitions;
import fastrsc.world.defs.ItemDef;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * A staff edit made to the stored row of a character no world holds (docs/staff-edits.md §3): what the world's own paths
 * would leave, read from the realm's conf and definitions. Each edit is whole or refused: an item moved is taken from one
 * container and put in the other together, or neither when the other has no room; a batch's edits all, or none. A world
 * holding the character tries a batch here first, on its player as a row ({@code playing}), before it makes any of it.
 * A deliberate deviation (design §2, D-staff-edits).
 *
 * @param bankSize {@code World.maxBankSize} of the realm's worlds
 * @param restrictItemId {@code restrict_item_id}, -1 for none
 * @param levelLimit {@code player_level_limit}
 * @param uncappedExperience no {@code want_experience_cap} ({@code Xp.uncapped})
 * @param experienceCap what a skill's experience set is held at, in quarter points: {@code experience_limit} read unsigned
 *     under {@code want_experience_cap}, else -1 for none
 * @param fatigue {@code want_fatigue}
 * @param quests whether quest stages are kept: not on a world with {@code want_openpk_points} (Player.java:2852-2854)
 * @param skills the realm's skill names
 * @param wield the realm's rules of putting an item on, the ones its worlds' equip reads
 * @param maxItemId the highest item id a container may be given: the client's, for a player in play
 * @param playing whether the row is a player's in play, whose inventory may be dropped at its feet
 */
public record StoredEdits(Definitions defs, int bankSize, int restrictItemId, int levelLimit, boolean uncappedExperience,
        long experienceCap, boolean fatigue, boolean quests, List<String> skills, fastrsc.server.player.Wield wield, int maxItemId,
        boolean playing) {

    /** The rules of a stored character's edits: any item id, no drop. */
    public StoredEdits(Definitions defs, int bankSize, int restrictItemId, int levelLimit, boolean uncappedExperience, long experienceCap,
            boolean fatigue, boolean quests, List<String> skills, fastrsc.server.player.Wield wield) {
        this(defs, bankSize, restrictItemId, levelLimit, uncappedExperience, experienceCap, fatigue, quests, skills, wield,
                fastrsc.server.protocol.ClientProfile.UNBOUNDED, false);
    }

    public static final int INVENTORY_SIZE = fastrsc.server.model.player.Player.INVENTORY_SIZE;

    /** What an edit did: the row it leaves, what it read and left (JSON objects) and its line; or why it was refused. */
    public record Result(CharacterRow next, String before, String after, String line, String refused) {

        static Result refused(String why) {
            return new Result(null, null, null, null, why);
        }

        public boolean applied() {
            return refused == null;
        }
    }

    /** {@code e} made to {@code r}. */
    public Result apply(CharacterRow r, StaffEdit e) {
        return switch (e) {
            case StaffEdit.Remove x -> remove(r, x);
            case StaffEdit.Spawn x -> spawn(r, x);
            case StaffEdit.Move x -> move(r, x);
            case StaffEdit.Drop x -> playing ? drop(r, x) : Result.refused("an item is dropped only where the character plays");
            case StaffEdit.Stat x -> stat(r, x);
            case StaffEdit.Experience x -> experience(r, x);
            case StaffEdit.Location x -> location(r, x);
            case StaffEdit.Quest x -> quest(r, x);
            case StaffEdit.Cache x -> cache(r, x);
            case StaffEdit.Fatigue x -> fatigue(r, x);
            case StaffEdit.Equip x -> equip(r, x);
            case StaffEdit.Unequip x -> unequip(r, x);
            case StaffEdit.Batch x -> batch(r, x);
        };
    }

    /**
     * The batch's edits made in order, each to the row the ones before it left: what each read and left as JSON arrays, in
     * order, and their lines one a line; refused, with the edit's number ({@link #numbered}), at the first refused.
     */
    private Result batch(CharacterRow r, StaffEdit.Batch b) {
        CharacterRow row = r;
        List<String> before = new ArrayList<>();
        List<String> after = new ArrayList<>();
        List<String> lines = new ArrayList<>();
        for (int i = 0; i < b.edits().size(); i++) {
            Result one = apply(row, b.edits().get(i));
            if (!one.applied()) {
                return Result.refused(numbered(i, one.refused()));
            }
            row = one.next();
            before.add(one.before());
            after.add(one.after());
            lines.add(one.line());
        }
        return new Result(row, StaffEdit.array(before), StaffEdit.array(after), String.join("\n", lines), null);
    }

    /** A batch's refusal: the refused edit's number, from 1, then why. */
    public static String numbered(int index, String why) {
        return "edit " + (index + 1) + ": " + why;
    }

    // ---- items ----

    /** The three containers as lists of slots, each list in slot order. */
    private static final class Boxes {
        final List<CharacterRow.Slot> inventory;
        final List<CharacterRow.Slot> bank;
        final List<CharacterRow.Slot> equipment;

        Boxes(CharacterRow r) {
            inventory = new ArrayList<>(r.inventory());
            inventory.sort(java.util.Comparator.comparingInt(CharacterRow.Slot::slot));
            bank = new ArrayList<>(r.bank());
            bank.sort(java.util.Comparator.comparingInt(CharacterRow.Slot::slot));
            equipment = new ArrayList<>(r.equipment());
        }

        List<CharacterRow.Slot> of(StaffEdit.Box b) {
            return switch (b) {
                case INVENTORY -> inventory;
                case BANK -> bank;
                case EQUIPMENT -> equipment;
            };
        }

        /** The slot {@code slot} of {@code b}: an inventory's or a bank's by its place, the equipment's by its slot; null for none. */
        CharacterRow.Slot at(StaffEdit.Box b, int slot) {
            if (b == StaffEdit.Box.EQUIPMENT) {
                for (CharacterRow.Slot s : equipment) {
                    if (s.slot() == slot) {
                        return s;
                    }
                }
                return null;
            }
            List<CharacterRow.Slot> l = of(b);
            return slot < l.size() ? l.get(slot) : null;
        }

        CharacterRow row(CharacterRow r) {
            return withItems(r, numbered(inventory), equipment, numbered(bank));
        }

        private static List<CharacterRow.Slot> numbered(List<CharacterRow.Slot> l) {
            List<CharacterRow.Slot> out = new ArrayList<>(l.size());
            for (int i = 0; i < l.size(); i++) {
                CharacterRow.Slot s = l.get(i);
                out.add(new CharacterRow.Slot(i, s.id(), s.amount(), s.noted(), s.wielded()));
            }
            return out;
        }
    }

    /** The slot named, if it still holds what the page saw; else why not. */
    private static String stillHolds(Boxes b, StaffEdit.Box box, int slot, int item, boolean noted, int expected) {
        CharacterRow.Slot s = b.at(box, slot);
        if (s == null || s.id() != item || s.noted() != noted || s.amount() != expected) {
            return "the " + box.key() + " slot no longer holds what the page showed";
        }
        return null;
    }

    private ItemDef def(int id) {
        return defs.item(id);
    }

    /** Why the item is none a container of a stored character may be given ({@link fastrsc.server.player.Items#known}); null when it is. */
    private String unknown(int id) {
        return fastrsc.server.player.Items.known(def(id), id, restrictItemId, maxItemId) ? null
                : UNKNOWN_ITEM;
    }

    /** The refusal of an item no container may be given, live or stored. */
    public static final String UNKNOWN_ITEM = fastrsc.server.player.Wield.UNKNOWN_ITEM;

    private String name(int id) {
        ItemDef d = def(id);
        return d == null ? "item " + id : d.name();
    }

    private boolean stacks(int id, boolean noted) {
        ItemDef d = def(id);
        return noted || d != null && d.isStackable();
    }

    /** Takes {@code amount} from the slot: a part of a stack, else the whole slot. */
    private static void take(Boxes b, StaffEdit.Box box, int slot, int amount) {
        List<CharacterRow.Slot> l = b.of(box);
        CharacterRow.Slot s = b.at(box, slot);
        int i = l.indexOf(s);
        if (s.amount() > amount) {
            l.set(i, new CharacterRow.Slot(s.slot(), s.id(), s.amount() - amount, s.noted(), s.wielded()));
        } else {
            l.remove(i);
        }
    }

    /**
     * Why the inventory cannot take {@code amount} of the item, as {@code Inventory.add} would leave nothing at the
     * player's feet; null when it can. One that does not stack takes a slot each.
     */
    private String inventoryRoom(List<CharacterRow.Slot> inv, int id, int amount, boolean noted) {
        String unknown = unknown(id);
        if (unknown != null) {
            return unknown;
        }
        int needed;
        if (!stacks(id, noted)) {
            needed = amount;
        } else {
            needed = 1;
            for (CharacterRow.Slot s : inv) {
                if (s.id() == id && s.noted() == noted && s.amount() != Integer.MAX_VALUE) {
                    needed = (long) s.amount() + amount > Integer.MAX_VALUE ? 1 : 0;
                    break;
                }
            }
        }
        return INVENTORY_SIZE - inv.size() < needed ? "the inventory has no room for it" : null;
    }

    /** {@code Inventory.add} of {@code amount}, which {@link #inventoryRoom} has found room for; one a slot where it does not stack. */
    private void inventoryPut(List<CharacterRow.Slot> inv, int id, int amount, boolean noted) {
        if (!stacks(id, noted)) {
            for (int k = 0; k < amount; k++) {
                inv.add(new CharacterRow.Slot(inv.size(), id, 1, noted, false));
            }
            return;
        }
        for (int i = 0; i < inv.size(); i++) {
            CharacterRow.Slot s = inv.get(i);
            if (s.id() == id && s.noted() == noted && s.amount() != Integer.MAX_VALUE) {
                long sum = (long) s.amount() + amount;
                inv.set(i, new CharacterRow.Slot(s.slot(), id, (int) Math.min(sum, Integer.MAX_VALUE), noted, s.wielded()));
                if (sum > Integer.MAX_VALUE) {
                    inv.add(new CharacterRow.Slot(inv.size(), id, (int) (sum - Integer.MAX_VALUE), noted, false));
                }
                return;
            }
        }
        inv.add(new CharacterRow.Slot(inv.size(), id, amount, noted, false));
    }

    /** Why the bank cannot take the item, as {@code Bank.add} refuses it (no stack of it and no free slot); null when it can. */
    private String bankRoom(List<CharacterRow.Slot> bank, int id) {
        String unknown = unknown(id);
        if (unknown != null) {
            return unknown;
        }
        for (CharacterRow.Slot s : bank) {
            if (s.id() == id && s.amount() != Integer.MAX_VALUE) {
                return null;
            }
        }
        return bank.size() >= bankSize ? "the bank has no room for it" : null;
    }

    /** {@code Bank.add}: onto the first stack of the id, notes never kept; a full stack filled and a second opened with the rest. */
    private static void bankPut(List<CharacterRow.Slot> bank, int id, int amount) {
        for (int i = 0; i < bank.size(); i++) {
            CharacterRow.Slot s = bank.get(i);
            if (s.id() == id && s.amount() != Integer.MAX_VALUE) {
                long sum = (long) s.amount() + amount;
                bank.set(i, new CharacterRow.Slot(s.slot(), id, (int) Math.min(sum, Integer.MAX_VALUE), false, false));
                if (sum > Integer.MAX_VALUE) {
                    bank.add(new CharacterRow.Slot(bank.size(), id, (int) (sum - Integer.MAX_VALUE), false, false));
                }
                return;
            }
        }
        bank.add(new CharacterRow.Slot(bank.size(), id, amount, false, false));
    }

    /** How much of the item each container holds, as a JSON object. */
    static String counts(List<CharacterRow.Slot> inventory, List<CharacterRow.Slot> bank, List<CharacterRow.Slot> equipment, int id) {
        return new StaffEdit.Json().i("inventory", count(inventory, id)).i("bank", count(bank, id)).i("equipment", count(equipment, id)).done();
    }

    private static long count(List<CharacterRow.Slot> l, int id) {
        long n = 0;
        for (CharacterRow.Slot s : l) {
            if (s.id() == id) {
                n += s.amount();
            }
        }
        return n;
    }

    private Result remove(CharacterRow r, StaffEdit.Remove x) {
        Boxes b = new Boxes(r);
        String not = stillHolds(b, x.from(), x.slot(), x.item(), x.noted(), x.expected());
        if (not != null) {
            return Result.refused(not);
        }
        String before = counts(b.inventory, b.bank, b.equipment, x.item());
        take(b, x.from(), x.slot(), x.amount());
        return new Result(b.row(r), before, counts(b.inventory, b.bank, b.equipment, x.item()),
                "removed " + x.amount() + " " + name(x.item()) + " from the " + x.from().key(), null);
    }

    /** A playing row's drop: the amount out of the inventory slot, onto the ground the row does not hold. */
    private Result drop(CharacterRow r, StaffEdit.Drop x) {
        Boxes b = new Boxes(r);
        String not = stillHolds(b, StaffEdit.Box.INVENTORY, x.slot(), x.item(), x.noted(), x.expected());
        if (not != null) {
            return Result.refused(not);
        }
        String before = counts(b.inventory, b.bank, b.equipment, x.item());
        take(b, StaffEdit.Box.INVENTORY, x.slot(), x.amount());
        return new Result(b.row(r), before, counts(b.inventory, b.bank, b.equipment, x.item()),
                "dropped " + x.amount() + " " + name(x.item()), null);
    }

    private Result spawn(CharacterRow r, StaffEdit.Spawn x) {
        if (x.noted() && def(x.item()) != null && !fastrsc.server.player.Items.noteable(def(x.item()))) {
            return Result.refused(name(x.item()) + " has no note");
        }
        Boxes b = new Boxes(r);
        String room = x.to() == StaffEdit.Box.INVENTORY ? inventoryRoom(b.inventory, x.item(), x.amount(), x.noted()) : bankRoom(b.bank, x.item());
        if (room != null) {
            return Result.refused(room);
        }
        String before = counts(b.inventory, b.bank, b.equipment, x.item());
        if (x.to() == StaffEdit.Box.INVENTORY) {
            inventoryPut(b.inventory, x.item(), x.amount(), x.noted());
        } else {
            bankPut(b.bank, x.item(), x.amount());
        }
        return new Result(b.row(r), before, counts(b.inventory, b.bank, b.equipment, x.item()),
                "made " + x.amount() + " " + name(x.item()) + " in the " + x.to().key(), null);
    }

    private Result move(CharacterRow r, StaffEdit.Move x) {
        Boxes b = new Boxes(r);
        String not = stillHolds(b, x.from(), x.slot(), x.item(), x.noted(), x.expected());
        if (not != null) {
            return Result.refused(not);
        }
        // A withdrawal from the bank is never noted; the bank keeps no notes.
        String before = counts(b.inventory, b.bank, b.equipment, x.item());
        // The source taken first: the slot it frees counts for the destination, as the world's take-then-add does.
        take(b, x.from(), x.slot(), x.amount());
        String room = x.to() == StaffEdit.Box.INVENTORY ? inventoryRoom(b.inventory, x.item(), x.amount(), false) : bankRoom(b.bank, x.item());
        if (room != null) {
            return Result.refused(room);
        }
        if (x.to() == StaffEdit.Box.INVENTORY) {
            inventoryPut(b.inventory, x.item(), x.amount(), false);
        } else {
            bankPut(b.bank, x.item(), x.amount());
        }
        return new Result(b.row(r), before, counts(b.inventory, b.bank, b.equipment, x.item()),
                "moved " + x.amount() + " " + name(x.item()) + " from the " + x.from().key() + " to the " + x.to().key(), null);
    }

    /**
     * What a world's equip of the inventory slot's item would leave ({@code Items.equip}, from the inventory), refused whole
     * where the world's would refuse or let anything fall ({@link fastrsc.server.player.Wield#staffRefusal}). With the
     * equipment tab: a form-fitting swap first, the swapped item put where an add puts it; what comes off taken from the
     * tab in slot order; the last unnoted stack of the id taken out; what came off added to the inventory, a chain top as
     * its body; the item into its slot, onto a stack of its id there. Without: each wielded inventory item it affects
     * unwielded, then it wielded. A forced equip passes the quest requirements only,
     * a deliberate deviation (design §2, D-staff-edits).
     */
    private Result equip(CharacterRow r, StaffEdit.Equip x) {
        Boxes b = new Boxes(r);
        String not = stillHolds(b, StaffEdit.Box.INVENTORY, x.slot(), x.item(), x.noted(), x.expected());
        if (not != null) {
            return Result.refused(not);
        }
        List<fastrsc.server.player.Wield.Held> inv = new ArrayList<>(b.inventory.size());
        for (CharacterRow.Slot s : b.inventory) {
            inv.add(new fastrsc.server.player.Wield.Held(s.id(), s.amount(), s.noted(), s.wielded()));
        }
        int[] worn = new int[fastrsc.server.model.player.Player.EQUIPMENT_SLOTS];
        int[] wornAmount = new int[worn.length];
        java.util.Arrays.fill(worn, -1);
        for (CharacterRow.Slot s : b.equipment) {
            if (s.slot() >= 0 && s.slot() < worn.length) {
                worn[s.slot()] = s.id();
                wornAmount[s.slot()] = s.amount();
            }
        }
        boolean male = r.appearance().male();
        String no = wield.staffRefusal(wearer(r, b, male), inv, worn, wornAmount, x.slot(), x.force(), id -> unknown(id) == null);
        if (no != null) {
            return Result.refused(no);
        }
        int on = wield.putOn(x.item(), male);
        var moves = wield.equipMoves(male, inv, worn, x.slot());
        String before = movedCounts(moves, counter(b));
        if (wield.tab()) {
            if (on != x.item()) {
                b.inventory.remove(x.slot());
                inventoryPut(b.inventory, on, 1, false);
            }
            List<CharacterRow.Slot> off = new ArrayList<>();
            for (int slot : wield.conflicting(worn, on)) {
                CharacterRow.Slot s = b.at(StaffEdit.Box.EQUIPMENT, slot);
                b.equipment.remove(s);
                off.add(s);
            }
            int last = -1;
            for (int i = b.inventory.size() - 1; i >= 0 && last < 0; i--) {
                if (b.inventory.get(i).id() == on && !b.inventory.get(i).noted()) {
                    last = i;
                }
            }
            CharacterRow.Slot put = b.inventory.remove(last);
            for (CharacterRow.Slot s : off) {
                inventoryPut(b.inventory, wield.chainBodyOf(s.id()), s.amount(), false);
            }
            int slot = def(on).wornItemIndex();
            CharacterRow.Slot there = b.at(StaffEdit.Box.EQUIPMENT, slot);
            if (there == null) {
                b.equipment.add(new CharacterRow.Slot(slot, on, put.amount(), false, true));
            } else if (there.id() == on && def(on).isStackable()) {
                b.equipment.set(b.equipment.indexOf(there), new CharacterRow.Slot(slot, on, there.amount() + put.amount(), false, there.wielded()));
            } else {
                throw new IllegalStateException("the slot an equip puts on is still filled after what it takes off");
            }
        } else {
            for (int i = 0; i < b.inventory.size(); i++) {
                CharacterRow.Slot s = b.inventory.get(i);
                if (s.wielded() && wield.affects(on, s.id())) {
                    b.inventory.set(i, new CharacterRow.Slot(s.slot(), s.id(), s.amount(), s.noted(), false));
                }
            }
            CharacterRow.Slot s = b.inventory.get(x.slot());
            b.inventory.set(x.slot(), new CharacterRow.Slot(s.slot(), s.id(), s.amount(), s.noted(), true));
        }
        return new Result(b.row(r), before, movedCounts(moves, counter(b)), "equipped " + name(on) + (x.force() ? ", forced" : ""), null);
    }

    /**
     * What a world's unequip of the worn item would leave ({@code Items.unequip}), refused whole where the world's would
     * refuse ({@link fastrsc.server.player.Wield#staffUnequipRefusal}): the equipment tab's item, whole, out of its slot and
     * added to the inventory, a chain top as its body; an inventory item unwielded in place.
     */
    private Result unequip(CharacterRow r, StaffEdit.Unequip x) {
        Boxes b = new Boxes(r);
        String not = stillHolds(b, x.from(), x.slot(), x.item(), x.noted(), x.expected());
        if (not != null) {
            return Result.refused(not);
        }
        boolean fromTab = x.from() == StaffEdit.Box.EQUIPMENT;
        CharacterRow.Slot s = b.at(x.from(), x.slot());
        String no = wield.staffUnequipRefusal(wearer(r, b, r.appearance().male()), fromTab,
                new fastrsc.server.player.Wield.Held(s.id(), s.amount(), s.noted(), s.wielded()), b.inventory.size(), id -> unknown(id) == null,
                r.x(), r.y());
        if (no != null) {
            return Result.refused(no);
        }
        int off = wield.chainBodyOf(x.item());
        var moves = wield.unequipMoves(x.item());
        String before = movedCounts(moves, counter(b));
        if (fromTab) {
            b.equipment.remove(s);
            inventoryPut(b.inventory, off, s.amount(), s.noted());
        } else {
            b.inventory.set(x.slot(), new CharacterRow.Slot(s.slot(), s.id(), s.amount(), s.noted(), false));
        }
        return new Result(b.row(r), before, movedCounts(moves, counter(b)), "unequipped " + name(x.item()), null);
    }

    /** What the wield rules read of a stored character, its containers as {@code b} holds them. */
    private fastrsc.server.player.Wield.Wearer wearer(CharacterRow r, Boxes b, boolean male) {
        boolean tab = wield.tab();
        return new fastrsc.server.player.Wield.Wearer() {
            @Override
            public int maxLevel(int skill) {
                return r.maxLevel()[skill];
            }

            @Override
            public int questStage(int quest) {
                return r.quests().getOrDefault(quest, 0);
            }

            @Override
            public boolean male() {
                return male;
            }

            @Override
            public int ironMan() {
                return r.ironMan() == null ? 0 : r.ironMan().mode();
            }

            /** {@code Items.hasEquipped}: the equipment tab on a realm with it, else the inventory's wielded items. */
            @Override
            public boolean wearing(int id) {
                if (tab) {
                    return b.equipment.stream().anyMatch(s -> s.id() == id);
                }
                return b.inventory.stream().anyMatch(s -> s.id() == id && s.wielded());
            }
        };
    }

    /** How much of an id a character holds in a container: the inventory unworn, worn in the inventory, the bank, the equipment tab. */
    interface Counter {
        long count(String box, int id);
    }

    static final java.util.List<String> MOVED_BOXES = java.util.List.of("inventory", "worn", "bank", "equipment");

    /**
     * What an equip or an unequip read and left of every item it moves ({@link fastrsc.server.player.Wield#equipMoves}), as a
     * JSON object: for each, by the id it starts as, how much of it and of the ids it may end as each container holds, under
     * the keys "id container". Live and stored alike.
     */
    static String movedCounts(java.util.Map<Integer, java.util.Set<Integer>> moves, Counter c) {
        StaffEdit.Json j = new StaffEdit.Json();
        for (var m : moves.entrySet()) {
            for (String box : MOVED_BOXES) {
                long n = 0;
                for (int id : m.getValue()) {
                    n += c.count(box, id);
                }
                j.i(m.getKey() + " " + box, n);
            }
        }
        return j.done();
    }

    private static Counter counter(Boxes b) {
        return (box, id) -> {
            long n = 0;
            List<CharacterRow.Slot> l = switch (box) {
                case "inventory", "worn" -> b.inventory;
                case "bank" -> b.bank;
                default -> b.equipment;
            };
            for (CharacterRow.Slot s : l) {
                if (s.id() == id && (!box.equals("inventory") || !s.wielded()) && (!box.equals("worn") || s.wielded())) {
                    n += s.amount();
                }
            }
            return n;
        };
    }

    // ---- the rest ----

    private Result stat(CharacterRow r, StaffEdit.Stat x) {
        if (x.skill() >= r.level().length || x.skill() >= skills.size()) {
            return Result.refused("no such skill on this realm");
        }
        int max = Math.clamp(x.max(), 1, levelLimit);
        int[] level = r.level().clone();
        int[] maxLevel = r.maxLevel().clone();
        long[] xp = r.xp().clone();
        int s = x.skill();
        String before = new StaffEdit.Json().i("current", level[s]).i("max", maxLevel[s]).i("xp", xp[s]).done();
        if (max != maxLevel[s]) {
            // Skills.setLevelTo (Skills.java:368-381), as ::setstat sets it.
            xp[s] = fastrsc.server.player.Xp.fromInt(uncappedExperience, fastrsc.server.login.SkillTable.experienceForLevel(max));
            maxLevel[s] = max;
            level[s] = max;
        }
        level[s] = x.current();
        String after = new StaffEdit.Json().i("current", level[s]).i("max", maxLevel[s]).i("xp", xp[s]).done();
        CharacterRow next = new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(),
                r.lastIp(), r.fatigue(), r.combatStyle(), r.questPoints(), level, maxLevel, xp, r.inventory(), r.equipment(), r.bank(), r.cache(),
                r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(), r.presets(), r.expCaps(),
                r.accountVersion(), r.accountBanned(), r.userFlags(), r.recoveryChangeSet(), r.socials());
        return new Result(next, before, after, "set " + skills.get(s) + " to " + level[s] + "/" + maxLevel[s], null);
    }

    /**
     * The quarter points an experience edit of {@code whole} sets, as {@code ::setxp} holds what it is given
     * (Admins.java:3270-3275, Skills.java:132-134): uncapped, the count itself; under {@code want_experience_cap}, held at
     * {@code cap} where one is set, then upstream's int. Null when it does not fit that int, which the command would wrap.
     */
    public static Long experienceSet(boolean uncapped, long cap, long whole) {
        long quarters = whole * 4;
        if (uncapped) {
            return fastrsc.server.player.Xp.set(true, quarters);
        }
        if (quarters > fastrsc.server.player.Xp.UNSIGNED_INT_MAX) {
            return null;
        }
        if (cap >= 0 && quarters >= cap) {
            quarters = cap;
        }
        return fastrsc.server.player.Xp.set(false, quarters);
    }

    /** The {@code cap} of {@link #experienceSet} on a realm of {@code sc}. */
    public static long experienceCap(fastrsc.world.config.ServerConfig sc, boolean uncapped) {
        return uncapped ? -1 : Integer.toUnsignedLong(sc.game().experienceLimit());
    }

    /** Why an experience edit is refused where {@link #experienceSet} gives null. */
    static String experienceRefusal() {
        return "this realm holds at most " + grouped(fastrsc.server.player.Xp.UNSIGNED_INT_MAX / 4) + " experience a skill";
    }

    private static String grouped(long n) {
        return String.format(java.util.Locale.ROOT, "%,d", n);
    }

    /** A skill's levels and experience, as an edit of them reads and leaves them. */
    static String skillJson(int current, int max, long xp) {
        return new StaffEdit.Json().i("current", current).i("max", max).i("xp", xp).done();
    }

    /** The line an experience edit answers with. */
    static String experienceLine(String skill, long xp, int current, int max) {
        return "set " + skill + " experience to " + grouped(fastrsc.server.player.Xp.stored(xp) / 4) + " at " + current + "/" + max;
    }

    private Result experience(CharacterRow r, StaffEdit.Experience x) {
        int s = x.skill();
        if (s >= r.level().length || s >= skills.size()) {
            return Result.refused("no such skill on this realm");
        }
        Long set = experienceSet(uncappedExperience, experienceCap, x.xp());
        if (set == null) {
            return Result.refused(experienceRefusal());
        }
        int[] level = r.level().clone();
        int[] maxLevel = r.maxLevel().clone();
        long[] xp = r.xp().clone();
        String before = skillJson(level[s], maxLevel[s], xp[s]);
        // Skills.setExperience (Skills.java:132-151): both levels move by what the maximum moves, the current level's
        // drain or boost kept.
        xp[s] = set;
        int moved = fastrsc.server.login.SkillTable.levelForExperience(set, levelLimit) - maxLevel[s];
        level[s] += moved;
        maxLevel[s] += moved;
        CharacterRow next = new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(),
                r.lastIp(), r.fatigue(), r.combatStyle(), r.questPoints(), level, maxLevel, xp, r.inventory(), r.equipment(), r.bank(), r.cache(),
                r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(), r.presets(), r.expCaps(),
                r.accountVersion(), r.accountBanned(), r.userFlags(), r.recoveryChangeSet(), r.socials());
        return new Result(next, before, skillJson(level[s], maxLevel[s], xp[s]), experienceLine(skills.get(s), xp[s], level[s], maxLevel[s]),
                null);
    }

    private Result location(CharacterRow r, StaffEdit.Location x) {
        if (!fastrsc.world.map.WorldArea.withinWorld(x.x(), x.y())) {
            return Result.refused("Invalid coordinates");
        }
        CharacterRow next = new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), x.x(), x.y(), r.createdAt(), r.lastLogin(),
                r.lastIp(), r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), r.inventory(), r.equipment(), r.bank(),
                r.cache(), r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(), r.presets(),
                r.expCaps(), r.accountVersion(), r.accountBanned(), r.userFlags(), r.recoveryChangeSet(), r.socials());
        return new Result(next, tile(r.x(), r.y()), tile(x.x(), x.y()), "moved to (" + x.x() + ", " + x.y() + ") from (" + r.x() + ", " + r.y() + ")",
                null);
    }

    static String tile(int x, int y) {
        return new StaffEdit.Json().i("x", x).i("y", y).done();
    }

    private Result quest(CharacterRow r, StaffEdit.Quest x) {
        if (!quests) {
            return Result.refused("this realm keeps no quest stages");
        }
        Map<Integer, Integer> q = new LinkedHashMap<>(r.quests());
        Integer was = q.get(x.quest());
        q.put(x.quest(), x.stage());
        CharacterRow next = new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(),
                r.lastIp(), r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), r.inventory(), r.equipment(), r.bank(),
                r.cache(), q, r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(), r.presets(),
                r.expCaps(), r.accountVersion(), r.accountBanned(), r.userFlags(), r.recoveryChangeSet(), r.socials());
        return new Result(next, stage(was), stage(x.stage()), "set quest " + x.quest() + " to stage " + x.stage(), null);
    }

    static String stage(Integer stage) {
        return new StaffEdit.Json().raw("stage", stage == null ? "null" : String.valueOf(stage)).done();
    }

    /** Why a cache key is not the website's to change: {@code ::setcache}'s and {@code ::deletecache}'s refusals; null when it is. */
    public static String cacheRefusal(String key) {
        if (key.equals("invisible")) {
            return "Can not change that cache value. Use ::invisible instead.";
        }
        if (key.equals("invulnerable")) {
            return "Can not change that cache value. Use ::invulnerable instead.";
        }
        if (CharacterStore.Flag.NAMES.contains(key)) {
            return "Can not change that cache value: it is the user's, set on the player page.";
        }
        return null;
    }

    private Result cache(CharacterRow r, StaffEdit.Cache x) {
        String no = cacheRefusal(x.key());
        if (no != null) {
            return Result.refused(no);
        }
        Map<String, Object> cache = new TreeMap<>(r.cache());
        Object was = cache.get(x.key());
        if (x.value() == null) {
            if (was == null) {
                return Result.refused("no cache key " + x.key());
            }
            cache.remove(x.key());
        } else {
            cache.put(x.key(), x.typed());
        }
        CharacterRow next = new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(),
                r.lastIp(), r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), r.inventory(), r.equipment(), r.bank(),
                cache, r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(), r.presets(),
                r.expCaps(), r.accountVersion(), r.accountBanned(), r.userFlags(), r.recoveryChangeSet(), r.socials());
        return new Result(next, cacheValue(was), cacheValue(x.value() == null ? null : x.typed()),
                x.value() == null ? "removed cache key " + x.key() : "set cache key " + x.key() + " to " + x.value(), null);
    }

    static String cacheValue(Object v) {
        StaffEdit.Json j = new StaffEdit.Json();
        if (v == null) {
            return j.raw("value", "null").done();
        }
        String type = v instanceof Integer ? "int" : v instanceof Long ? "long" : v instanceof Boolean ? "boolean" : "string";
        return j.s("type", type).s("value", String.valueOf(v)).done();
    }

    private Result fatigue(CharacterRow r, StaffEdit.Fatigue x) {
        if (!fatigue) {
            return Result.refused("this realm has no fatigue");
        }
        int now = x.percent() * 1500;
        CharacterRow next = new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(),
                r.lastIp(), now, r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), r.inventory(), r.equipment(), r.bank(),
                r.cache(), r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(), r.presets(),
                r.expCaps(), r.accountVersion(), r.accountBanned(), r.userFlags(), r.recoveryChangeSet(), r.socials());
        return new Result(next, fatigueJson(r.fatigue()), fatigueJson(now), "set fatigue to " + x.percent() + "%", null);
    }

    static String fatigueJson(int fatigue) {
        return new StaffEdit.Json().i("fatigue", fatigue).done();
    }

    private static CharacterRow withItems(CharacterRow r, List<CharacterRow.Slot> inventory, List<CharacterRow.Slot> equipment,
            List<CharacterRow.Slot> bank) {
        return new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), r.x(), r.y(), r.createdAt(), r.lastLogin(), r.lastIp(),
                r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), List.copyOf(inventory), List.copyOf(equipment),
                List.copyOf(bank), r.cache(), r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(),
                r.ignores(), r.presets(), r.expCaps(), r.accountVersion(), r.accountBanned(), r.userFlags(), r.recoveryChangeSet(), r.socials());
    }
}
