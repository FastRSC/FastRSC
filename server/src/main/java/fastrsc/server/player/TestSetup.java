package fastrsc.server.player;

import fastrsc.server.login.SkillTable;
import fastrsc.server.login.WorldEntry;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;
import fastrsc.world.defs.ItemDef;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Set;

/**
 * The reference's test fixture commands, {@code ::testreset} and {@code ::setcachekey} (reference
 * plugins/com/openrsc/server/plugins/authentic/commands/TestSetup.java, cited below as TestSetup.java).
 * Only an admin reaches them, with the test capability on. A fixture never raises the issuer above
 * what upstream's own staff commands allow: {@code ::setgroup} gives no group above the issuer's
 * (Event.java:1036-1041), so neither does {@code "group"}.
 */
final class TestSetup {

    /** {@code Group.GROUP_NAMES}' ids (Group.java:20-32). */
    private static final Set<Integer> GROUPS = Set.of(0, 1, 2, 3, 5, 7, 8, 9, 10);
    /** The cache keys the clean slate keeps (TestSetup.java:676-692). */
    private static final Set<String> KEEP_EXACT = Set.of("bank_pin", "client_version", "openpk_points", "onexp_mode", "tutorial",
            "tutorial_appearance", "global_mute", "shadow_mute", "p_block_invites", "party_block_invites", "charge_remaining");
    private static final String[] KEEP_PREFIX = {"setting_", "want_", "show_"};

    private final GameWorld world;
    private final WorldEntry entry;
    private final Items items;
    private final SkillTable skills;
    TestSetup(GameWorld world, WorldEntry entry, Items items) {
        this.world = world;
        this.entry = entry;
        this.items = items;
        this.skills = entry.skills();
    }

    /** {@code onSetCacheKey} (TestSetup.java:112-121). */
    void setCacheKey(Player p, String[] args) {
        if (args.length < 1) {
            Items.message(p, "@red@setcachekey: <key> [<key> ...]");
            return;
        }
        for (String key : args) {
            p.cache.put(key, true);
        }
        Items.message(p, "@gre@setcachekey OK: " + String.join(", ", args) + " = true");
    }

    /** {@code onTestReset} (TestSetup.java:123-320). */
    void testReset(Player p, String[] args) {
        if (args.length < 1) {
            Items.message(p, "@red@testreset: expects a single JSON object, e.g. {\"tp\":[122,648],\"stats\":50}");
            return;
        }
        Map<String, Object> json;
        try {
            json = Json.object(String.join(" ", args).trim());
        } catch (Json.JsonException e) {
            Items.message(p, "@red@testreset: invalid JSON: " + e.getMessage());
            return;
        }
        String ackTag = json.containsKey("ack") ? " [ack:" + json.get("ack") + "]" : "";
        int group = json.containsKey("group") ? Json.getInt(json.get("group")) : -1;
        if (group >= 0 && !GROUPS.contains(group)) {
            Items.message(p, "@red@testreset FAILED" + ackTag + ": no group " + group);
            return;
        }
        if (group >= 0 && group < p.groupId) {
            Items.message(p, "@red@testreset FAILED" + ackTag + ": group " + group + " is above yours");
            return;
        }
        boolean doReset = !(json.get("reset") instanceof Boolean b) || b;
        int bankWiped = 0;
        int questsReset = 0;
        int flagsReset = 0;
        if (doReset) {
            wipeInventory(p);
            if (wipeEquipment(p) > 0) {
                wipeInventory(p);
            }
            bankWiped = wipeBank(p);
            setFatigue(p, 0);
            cure(p);
            removeSkull(p);
            tearDownCannon(p);
            // Player.resetCombatEvent: only a player in combat (Player.java:946-951).
            if (p.inCombat()) {
                world.resetCombat.accept(p);
            }
            p.combatTimer = world.gameTime() - 60_000;
            p.lastShot = 0;
            questsReset = resetQuestStages(p);
            flagsReset = resetCacheFlags(p);
        }
        if (json.containsKey("tp")) {
            List<Object> tp = Json.getArray(json.get("tp"));
            teleport(p, Json.getInt(tp.get(0)), Json.getInt(tp.get(1)));
        }
        boolean touchedSkills = false;
        if (json.containsKey("stats")) {
            int level = Json.getInt(json.get("stats"));
            for (int skill = 0; skill < skills.count(); skill++) {
                int target = skill == SkillTable.HITS ? Math.max(level, 10) : level;
                setLevelTo(p, skill, target);
                setLevel(p, skill, target);
            }
            touchedSkills = true;
        }
        if (json.containsKey("skills")) {
            for (Map.Entry<String, Object> e : Json.getObject(json.get("skills")).entrySet()) {
                int skill = resolveSkill(e.getKey());
                if (skill < 0) {
                    continue;
                }
                int level = Json.getInt(e.getValue());
                setLevelTo(p, skill, level);
                setLevel(p, skill, level);
            }
            touchedSkills = true;
        }
        if (json.containsKey("xp")) {
            for (Map.Entry<String, Object> e : Json.getObject(json.get("xp")).entrySet()) {
                int skill = resolveSkill(e.getKey());
                if (skill >= 0) {
                    setExperience(p, skill, Json.getInt(e.getValue()));
                }
            }
            touchedSkills = true;
        }
        if (json.containsKey("cur")) {
            for (Map.Entry<String, Object> e : Json.getObject(json.get("cur")).entrySet()) {
                int skill = resolveSkill(e.getKey());
                if (skill >= 0) {
                    setLevel(p, skill, Json.getInt(e.getValue()));
                }
            }
            touchedSkills = true;
        }
        if (touchedSkills) {
            p.send(entry.stats(p));
        }
        int bankAdded = 0;
        if (json.containsKey("bank")) {
            for (Object o : Json.getArray(json.get("bank"))) {
                List<Object> e = Json.getArray(o);
                int id = Json.getInt(e.get(0));
                int amount = e.size() > 1 ? Json.getInt(e.get(1)) : 1;
                if (id < 0 || amount <= 0) {
                    continue;
                }
                var _ = items.bankAdd(p, id, amount, true);
                bankAdded++;
            }
        }
        int questsSet = 0;
        if (json.containsKey("quests")) {
            for (Map.Entry<String, Object> e : Json.getObject(json.get("quests")).entrySet()) {
                int id;
                try {
                    id = Integer.parseInt(e.getKey());
                } catch (NumberFormatException ex) {
                    continue;
                }
                updateQuestStage(p, id, Json.getInt(e.getValue()));
                questsSet++;
            }
        }
        int questsDone = 0;
        if (json.containsKey("done")) {
            // applyQuestComplete (reference TestSetup.java:542-549): sendQuestComplete, which runs the quest's own reward.
            for (Object o : Json.getArray(json.get("done"))) {
                world.questComplete.accept(p, Json.getInt(o));
                questsDone++;
            }
        }
        if (doReset || questsSet > 0 || questsDone > 0) {
            world.calculateQuestPoints(p);
            p.send(entry.stats(p));
        }
        int cacheSet = json.containsKey("cache") ? applyCache(p, Json.getObject(json.get("cache"))) : 0;
        List<Integer> refused = new ArrayList<>();
        int wornAdded = json.containsKey("worn") ? addWornItems(p, Json.getArray(json.get("worn")), refused) : 0;
        int invAdded = json.containsKey("inv") ? addInventoryItems(p, Json.getArray(json.get("inv"))) : 0;
        if (json.containsKey("fatigue")) {
            int pct = Math.max(0, Math.min(100, Json.getInt(json.get("fatigue"))));
            setFatigue(p, pct * 1500);
        }
        int npcsSpawned = json.containsKey("spawnNpc") ? spawnNpcs(p, Json.getArray(json.get("spawnNpc"))) : 0;
        int npcsRemoved = json.containsKey("removeNpc") ? removeNpcs(Json.getArray(json.get("removeNpc"))) : 0;
        npcsRemoved += json.containsKey("removeNpcId") ? removeNpcIds(p, Json.getArray(json.get("removeNpcId"))) : 0;
        int sceneryAdded = json.containsKey("addScenery") ? addScenery(p, Json.getArray(json.get("addScenery"))) : 0;
        int sceneryRemoved = json.containsKey("removeScenery") ? removeScenery(Json.getArray(json.get("removeScenery"))) : 0;
        if (group >= 0) {
            // Player.setGroupID: the appearance carries the group (Player.java:1985-1988).
            p.groupId = group;
            world.socialsChanged.accept(p.usernameHash);
            p.appearanceChanged = true;
        }
        StringBuilder msg = new StringBuilder("@gre@testreset OK").append(ackTag);
        msg.append(doReset ? " (reset)" : " (additive)");
        if (doReset) {
            msg.append(" wiped ").append(bankWiped).append(" bank, reset ").append(questsReset).append(" quests + ").append(flagsReset)
                    .append(" flags;");
        }
        msg.append(" inv+").append(invAdded).append(" worn+").append(wornAdded).append(" bank+").append(bankAdded).append(" quests=")
                .append(questsSet).append(" done=").append(questsDone).append(" cache=").append(cacheSet).append(" npc+").append(npcsSpawned)
                .append("/-").append(npcsRemoved).append(" scenery+").append(sceneryAdded).append("/-").append(sceneryRemoved);
        if (group >= 0) {
            msg.append(" group=").append(group);
        }
        if (!refused.isEmpty()) {
            msg.append(" worn refused ").append(refused);
        }
        String summary = msg.toString();
        // With an ack the line waits for a 0-delay event, which runs in the next tick's event phase,
        // after this tick's position update (TestSetup.java:303-315).
        if (json.containsKey("ack")) {
            world.events.add(new fastrsc.server.event.WorldEvent("testreset ack", 0, () -> Items.message(p, summary)));
        } else {
            Items.message(p, summary);
        }
    }

    // ---- the clean slate (TestSetup.java:324-385) ----

    private void wipeInventory(Player p) {
        while (!p.inventory.isEmpty()) {
            items.inventoryRemoveWhole(p, p.inventory.get(0), true);
        }
    }

    private int wipeEquipment(Player p) {
        if (!world.config.custom().wantEquipmentTab()) {
            return 0;
        }
        int taken = 0;
        for (int slot = 0; slot < Player.EQUIPMENT_SLOTS; slot++) {
            Item i = p.equipment[slot];
            // unequipItem(request) updates the client (Equipment.java:157-159).
            if (i != null && items.unequip(p, i, Items.Source.EQUIPMENT, true, false)) {
                taken++;
            }
        }
        return taken;
    }

    private int wipeBank(Player p) {
        int wiped = 0;
        while (!p.bank.isEmpty()) {
            Item i = p.bank.get(p.bank.size() - 1);
            var _ = items.bankRemove(p, i.id, i.amount, true);
            wiped++;
        }
        return wiped;
    }

    /** {@code Player.setFatigue} (Player.java:1286-1293): sent only on a world with fatigue. */
    private void setFatigue(Player p, int fatigue) {
        if (world.config.game().wantFatigue()) {
            p.fatigue = fatigue;
            p.send(new Outbound.Fatigue(p.fatigue));
        } else {
            p.fatigue = 0;
        }
    }

    /** {@code Mob.cure} (Mob.java:896-908). */
    private static void cure(Player p) {
        fastrsc.server.combat.Poison.cure(p);
    }

    /** {@code Player.removeSkull} (Player.java:2570-2577): the appearance counts as changed either way. */
    private static void removeSkull(Player p) {
        Skulls.removeSkull(p);
    }

    /**
     * {@code tearDownCannon} (TestSetup.java:735-749): the firing stopped ({@code resetCannonEvent}, Player.java:598-603),
     * then the scenery at the cached cannon tile unregistered if it is a cannon at any stage (943, 946, 947, 948). Cannon
     * keys with nothing of the kind there leave the world as it is; the keys themselves go with the cache flags. The
     * coordinates are read as {@code Cache.getInt} reads them, which throws on a value that is no number.
     */
    private void tearDownCannon(Player p) {
        if (p.cannonEvent != null) {
            p.cannonEvent.stop();
            p.cannonEvent = null;
        }
        if (!p.cache.containsKey("cannon_x") || !p.cache.containsKey("cannon_y")) {
            return;
        }
        int cx = Death.cacheInt(p, "cannon_x");
        int cy = Death.cacheInt(p, "cannon_y");
        fastrsc.server.model.WorldObject cannon = world.sceneryChanges.sceneryAt(cx, cy);
        if (cannon != null && (cannon.id() == 943 || cannon.id() == 946 || cannon.id() == 947 || cannon.id() == 948)) {
            world.sceneryChanges.unregister(cannon);
        }
    }

    /** {@code resetQuestStages} (TestSetup.java:387-396), in the stage map's own order. */
    private int resetQuestStages(Player p) {
        int reset = 0;
        for (int id : p.questIterationOrder()) {
            if (p.quests.get(id) != 0) {
                updateQuestStage(p, id, 0);
                reset++;
            }
        }
        return reset;
    }

    /** {@code resetCacheFlags} (TestSetup.java:694-712). */
    private static int resetCacheFlags(Player p) {
        List<String> remove = new ArrayList<>();
        outer:
        for (String key : p.cache.keySet()) {
            // The crossing record is the running crossing's, which writes it at its next step and removes it as it ends;
            // upstream's cache never holds it, so it is neither removed nor counted here.
            if (KEEP_EXACT.contains(key) || key.equals(fastrsc.server.model.player.PlayerCache.RESUMABLE_CROSSING)) {
                continue;
            }
            for (String prefix : KEEP_PREFIX) {
                if (key.startsWith(prefix)) {
                    continue outer;
                }
            }
            remove.add(key);
        }
        for (String key : remove) {
            p.cache.remove(key);
        }
        // Upstream's cache holds the mute's end as mute_expires, which goes with the other keys; global_mute and
        // shadow_mute are kept (TestSetup.java:676-692).
        if (p.flags.muteExpires() != null) {
            p.flags = p.flags.with(fastrsc.server.persist.CharacterStore.Flag.MUTE_EXPIRES, null);
            return remove.size() + 1;
        }
        return remove.size();
    }

    // ---- the fields ----

    /**
     * {@code Player.teleport(x, y, false)} (Player.java:2932-2950): a fight ended first, then
     * {@code Player.setLocation(point, true)} and {@code Mob.setLocation} (Player.java:2953-2967, Mob.java:667-677).
     */
    private void teleport(Player p, int x, int y) {
        if (p.inCombat()) {
            p.lastOpponent = null;
            world.resetCombat.accept(p);
        }
        Walking.morphWalk(world, p, x, y);
        p.appearanceChanged = true;
        p.teleporting = true;
        p.x = x;
        p.y = y;
        p.lastMoved = world.gameTime();
        p.warnedToMove = false;
        world.regions.moved(p);
        Walking.reset(world, p);
        entry.sendWorldInfo(p);
    }

    /** {@code Skills.setLevelTo} (Skills.java:368-381): experience for the level, max and current to it. */
    private static void setLevelTo(Player p, int skill, int level) {
        p.xp[skill] = SkillTable.experienceForLevel(level);
        p.maxLevel[skill] = level;
        p.level[skill] = level;
    }

    private void setLevel(Player p, int skill, int level) {
        Experience.setLevel(world, p, skill, level);
    }

    private int resolveSkill(String key) {
        try {
            return Integer.parseInt(key);
        } catch (NumberFormatException e) {
            return skills.index(key.toLowerCase());
        }
    }

    /** {@code Player.updateQuestStage} (Player.java:2851-2857). */
    private void updateQuestStage(Player p, int id, int stage) {
        if (world.config.custom().wantOpenpkPoints()) {
            return;
        }
        p.setQuestStage(id, stage);
        entry.sendQuestInfo(p, id, stage);
    }

    /** {@code applyCache} (TestSetup.java:520-549), in the JSON object's hash order. */
    private static int applyCache(Player p, Map<String, Object> cache) {
        int count = 0;
        for (Map.Entry<String, Object> e : cache.entrySet()) {
            Object v = e.getValue();
            if (v instanceof Boolean b) {
                p.cache.put(e.getKey(), b);
            } else if (v instanceof Map<?, ?> m && m.containsKey("long")) {
                p.cache.put(e.getKey(), ((Number) m.get("long")).longValue());
            } else if (v instanceof Number n) {
                long l = n.longValue();
                if (l >= Integer.MIN_VALUE && l <= Integer.MAX_VALUE) {
                    p.cache.put(e.getKey(), (int) l);
                } else {
                    p.cache.put(e.getKey(), l);
                }
            } else {
                p.cache.put(e.getKey(), String.valueOf(v));
            }
            count++;
        }
        return count;
    }

    /** {@code addWornItems} (TestSetup.java:449-488). */
    private int addWornItems(Player p, List<Object> list, List<Integer> refused) {
        List<Integer> worn = new ArrayList<>();
        for (Object o : list) {
            List<Object> e = Json.getArray(o);
            int id = Json.getInt(e.get(0));
            int amount = e.size() > 1 ? Json.getInt(e.get(1)) : 1;
            if (id < 0 || amount <= 0) {
                continue;
            }
            ItemDef d = items.def(id);
            boolean wearable = d.isWearable() && (world.config.game().memberWorld() || !d.isMembersOnly());
            if (!wearable || Player.INVENTORY_SIZE - p.inventory.size() < 1) {
                refused.add(id);
                continue;
            }
            var _ = items.inventoryAdd(p, id, d.isStackable() ? amount : 1, false, true);
            int slot = Items.lastIndexById(p, id, false);
            Item item = slot < 0 ? null : p.inventory.get(slot);
            if (item != null && items.equip(p, item, Items.Source.INVENTORY, true, false)) {
                worn.add(id);
            } else {
                refused.add(id);
            }
        }
        int count = 0;
        for (int id : worn) {
            if (items.hasEquipped(p, id)) {
                count++;
            } else {
                refused.add(id);
            }
        }
        return count;
    }

    /** {@code Skills.setExperience} (Skills.java:132-151): the level moves with the experience, current and max alike. */
    private void setExperience(Player p, int skill, int exp) {
        int oldLevel = p.maxLevel[skill];
        p.xp[skill] = exp;
        int newLevel = SkillTable.levelForExperience(exp, world.config.game().playerLevelLimit());
        if (oldLevel != newLevel) {
            p.level[skill] += newLevel - oldLevel;
            p.maxLevel[skill] += newLevel - oldLevel;
            p.appearanceChanged = true;
        }
        Experience.sendStat(world, p, skill);
    }

    // ---- NPCs and scenery (TestSetup.java:583-675) ----

    /** {@code applySpawnNpc}: {@code [id, radius?, time?]} at the player's tile, gone after {@code time} minutes. */
    private int spawnNpcs(Player p, List<Object> spawns) {
        int count = 0;
        for (Object o : spawns) {
            List<Object> e = Json.getArray(o);
            int id = Json.getInt(e.get(0));
            int radius = e.size() > 1 ? Json.getInt(e.get(1)) : 1;
            int time = e.size() > 2 ? Json.getInt(e.get(2)) : 10;
            if (world.image.definitions().npc(id) == null) {
                continue;
            }
            fastrsc.server.model.Npc n = world.registerNpc(
                    new fastrsc.world.spawn.NpcLoc(id, p.x, p.y, p.x - radius, p.x + radius, p.y - radius, p.y + radius));
            n.shouldRespawn = false;
            // A SingleEvent's delay is milliseconds, run after as many ticks rounded up (DelayedEvent.java:15-17).
            long ticks = (long) Math.ceil(time * 60000.0 / world.gameTick);
            world.events.add(new fastrsc.server.event.WorldEvent("Test Spawn NPC", ticks, () -> world.removeNpc(n)));
            count++;
        }
        return count;
    }

    /** {@code applyRemoveNpc}: by server index; {@code EntityList.get} throws past its capacity. */
    private int removeNpcs(List<Object> indices) {
        int count = 0;
        for (Object o : indices) {
            fastrsc.server.model.Npc n = world.npcs[Json.getInt(o)];
            if (n == null) {
                continue;
            }
            world.unregisterNpc(n);
            count++;
        }
        return count;
    }

    /** {@code applyRemoveNpcId}: every NPC of each id in the player's view ({@code RegionManager.getLocalNpcs}). */
    private int removeNpcIds(Player p, List<Object> ids) {
        int count = 0;
        for (Object o : ids) {
            int id = Json.getInt(o);
            for (fastrsc.server.model.Npc n : entry.view().npcsInView(p)) {
                if (n.id == id) {
                    world.unregisterNpc(n);
                    count++;
                }
            }
        }
        return count;
    }

    /** {@code applyAddScenery}: {@code [id, x?, y?]}, the player's tile by default, direction 0. */
    private int addScenery(Player p, List<Object> scenery) {
        int count = 0;
        for (Object o : scenery) {
            List<Object> e = Json.getArray(o);
            int id = Json.getInt(e.get(0));
            int x = e.size() > 1 ? Json.getInt(e.get(1)) : p.x;
            int y = e.size() > 2 ? Json.getInt(e.get(2)) : p.y;
            if (!fastrsc.world.map.WorldArea.withinWorld(x, y) || world.image.definitions().scenery(id) == null) {
                continue;
            }
            world.sceneryChanges.register(new fastrsc.world.spawn.SceneryLoc(id, x, y, 0, 0));
            count++;
        }
        return count;
    }

    /** {@code applyRemoveScenery}: {@code [x, y]}, the first object of either kind on the tile. */
    private int removeScenery(List<Object> scenery) {
        int count = 0;
        for (Object o : scenery) {
            List<Object> e = Json.getArray(o);
            fastrsc.server.model.WorldObject obj = world.sceneryChanges.at(Json.getInt(e.get(0)), Json.getInt(e.get(1)));
            if (obj == null) {
                continue;
            }
            world.sceneryChanges.unregister(obj);
            count++;
        }
        return count;
    }

    /** {@code addInventoryItems} (TestSetup.java:418-441): a stack at once, else one slot at a time. */
    private int addInventoryItems(Player p, List<Object> list) {
        int count = 0;
        for (Object o : list) {
            List<Object> e = Json.getArray(o);
            int id = Json.getInt(e.get(0));
            int amount = e.size() > 1 ? Json.getInt(e.get(1)) : 1;
            if (id < 0 || amount <= 0) {
                continue;
            }
            if (items.def(id).isStackable()) {
                var _ = items.inventoryAdd(p, id, amount, false, true);
            } else {
                int n = Math.min(amount, Player.INVENTORY_SIZE - p.inventory.size());
                for (int j = 0; j < n; j++) {
                    var _ = items.inventoryAdd(p, id, 1, false, true);
                }
            }
            count++;
        }
        return count;
    }
}
