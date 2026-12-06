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
 * container and put in the other together, or neither when the other has no room.
 * A deliberate deviation (design §2, D-staff-edits).
 *
 * @param bankSize {@code World.maxBankSize} of the realm's worlds
 * @param restrictItemId {@code restrict_item_id}, -1 for none
 * @param levelLimit {@code player_level_limit}
 * @param uncappedExperience {@code uncapped_experience}
 * @param fatigue {@code want_fatigue}
 * @param quests whether quest stages are kept: not on a world with {@code want_openpk_points} (Player.java:2852-2854)
 * @param skills the realm's skill names
 */
public record StoredEdits(Definitions defs, int bankSize, int restrictItemId, int levelLimit, boolean uncappedExperience,
        boolean fatigue, boolean quests, List<String> skills) {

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
            case StaffEdit.Drop _ -> Result.refused("an item is dropped only where the character plays");
            case StaffEdit.Stat x -> stat(r, x);
            case StaffEdit.Location x -> location(r, x);
            case StaffEdit.Quest x -> quest(r, x);
            case StaffEdit.Cache x -> cache(r, x);
            case StaffEdit.Fatigue x -> fatigue(r, x);
        };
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
        return fastrsc.server.player.Items.known(def(id), id, restrictItemId, fastrsc.server.protocol.ClientProfile.UNBOUNDED) ? null
                : UNKNOWN_ITEM;
    }

    /** The refusal of an item no container may be given, live or stored. */
    public static final String UNKNOWN_ITEM = "no such item on this realm";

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
        // Into the inventory it goes as it was: noted from the bank never, as a withdrawal; the bank keeps no notes.
        boolean noted = x.to() == StaffEdit.Box.INVENTORY && x.from() != StaffEdit.Box.BANK && x.noted();
        String before = counts(b.inventory, b.bank, b.equipment, x.item());
        // The source taken first: the slot it frees counts for the destination, as the world's take-then-add does.
        take(b, x.from(), x.slot(), x.amount());
        String room = x.to() == StaffEdit.Box.INVENTORY ? inventoryRoom(b.inventory, x.item(), x.amount(), noted) : bankRoom(b.bank, x.item());
        if (room != null) {
            return Result.refused(room);
        }
        if (x.to() == StaffEdit.Box.INVENTORY) {
            inventoryPut(b.inventory, x.item(), x.amount(), noted);
        } else {
            bankPut(b.bank, x.item(), x.amount());
        }
        return new Result(b.row(r), before, counts(b.inventory, b.bank, b.equipment, x.item()),
                "moved " + x.amount() + " " + name(x.item()) + " from the " + x.from().key() + " to the " + x.to().key(), null);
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
                r.accountVersion(), r.accountBanned(), r.userFlags(), r.recoveryChangeSet());
        return new Result(next, before, after, "set " + skills.get(s) + " to " + level[s] + "/" + maxLevel[s], null);
    }

    private Result location(CharacterRow r, StaffEdit.Location x) {
        if (!fastrsc.world.map.WorldArea.withinWorld(x.x(), x.y())) {
            return Result.refused("Invalid coordinates");
        }
        CharacterRow next = new CharacterRow(r.id(), r.username(), r.password(), r.groupId(), x.x(), x.y(), r.createdAt(), r.lastLogin(),
                r.lastIp(), r.fatigue(), r.combatStyle(), r.questPoints(), r.level(), r.maxLevel(), r.xp(), r.inventory(), r.equipment(), r.bank(),
                r.cache(), r.quests(), r.kills(), r.appearance(), r.counts(), r.settings(), r.ironMan(), r.friends(), r.ignores(), r.presets(),
                r.expCaps(), r.accountVersion(), r.accountBanned(), r.userFlags(), r.recoveryChangeSet());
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
                r.expCaps(), r.accountVersion(), r.accountBanned(), r.userFlags(), r.recoveryChangeSet());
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
                r.expCaps(), r.accountVersion(), r.accountBanned(), r.userFlags(), r.recoveryChangeSet());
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
                r.expCaps(), r.accountVersion(), r.accountBanned(), r.userFlags(), r.recoveryChangeSet());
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
                r.ignores(), r.presets(), r.expCaps(), r.accountVersion(), r.accountBanned(), r.userFlags(), r.recoveryChangeSet());
    }
}
