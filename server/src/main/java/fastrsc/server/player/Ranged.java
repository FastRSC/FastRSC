package fastrsc.server.player;

import fastrsc.server.CheckResult;
import fastrsc.server.action.Actions;
import fastrsc.server.action.Triggers;
import fastrsc.server.action.WalkToAction;
import fastrsc.server.combat.Combat;
import fastrsc.server.event.GameEvent;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.GroundItem;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Item;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.rng.Stream;
import fastrsc.world.defs.ItemDef;
import java.util.Map;
import java.util.function.Supplier;

/**
 * Ranged attacks: the ranged branch of {@code AttackHandler} (handlers/AttackHandler.java:132-221),
 * {@code RangeEvent} for bows and crossbows and {@code ThrowingEvent} for thrown weapons
 * (event/rsc/impl/projectile), and {@code RangeUtils}' ammunition rules, drops, poison and the dragons'
 * opening breath. The hit lands through {@link fastrsc.server.combat.Projectiles}.
 */
final class Ranged {

    static final int RANGED = 4;
    /** {@code Prayers.PROTECT_FROM_MISSILES}. */
    private static final int PROTECT_FROM_MISSILES = 13;
    /** {@code RangeUtils.WEARABLE_ARROWS_ID}, {@code WEARABLE_BOLTS_ID}. */
    private static final int WEARABLE_ARROWS_ID = 1000;
    private static final int WEARABLE_BOLTS_ID = 1001;
    /** {@code Equipment.EquipmentSlot.SLOT_AMMO}. */
    private static final int SLOT_AMMO = 12;
    /** {@code Mob.DEFAULT_PROJECTILE_RADIUS} (Mob.java:41). */
    private static final int DEFAULT_PROJECTILE_RADIUS = 5;
    /** {@code KillType.RANGED}. */
    private static final int KILL_RANGED = 2;

    private static final int BRONZE_ARROWS = 11;
    private static final int CROSSBOW_BOLTS = 190;
    private static final int DRAGON_BOLTS = 1451;
    private static final int POISON_DRAGON_BOLTS = 1452;
    private static final int DRAGON_CROSSBOW = 1453;
    private static final int DRAGON_LONGBOW = 1454;
    private static final int RANGED_CAPE = 1524;
    private static final int RING_OF_AVARICE = 1319;

    /** {@code RangeUtils.BOWS}, {@code CROSSBOWS} and {@code SHORT_BOWS} (RangeUtils.java:33-44). */
    private static final int[] BOWS = {188, 189, 648, 649, 650, 651, 652, 653, 654, 655, 656, 657, 1454};
    private static final int[] CROSSBOWS = {59, 60, 1453};
    private static final int[] SHORT_BOWS = {189, 649, 651, 653, 655, 657};
    /** {@code Formulae.arrowIDs}, {@code boltIDs} and {@code throwingIDs} (Formulae.java:18-52), in their order. */
    private static final int[] ARROW_IDS = {1450, 1449, 723, 647, 646, 645, 644, 643, 642, 641, 640, 639, 638, 574, 11};
    private static final int[] BOLT_IDS = {786, 592, 190, 1451, 1452};
    private static final int[] THROWING_IDS = {
        1075, 1076, 1077, 1078, 1079, 1080, 1081, 1013, 1015, 1122, 1123, 1124, 1125, 1126, 1127, 1128, 1129, 1130, 1131, 1132, 1133,
        1134, 1070, 1069, 1068, 1024, 827, 1088, 1089, 1090, 1091, 1092, 1135, 1136, 1137, 1138, 1139, 1140,
    };
    /** {@code RangeUtils.THROWING_DARTS} (RangeUtils.java:92-105). */
    private static final int[] THROWING_DARTS = {1013, 1015, 1024, 1068, 1069, 1070, 1122, 1123, 1124, 1125, 1126, 1127};
    /**
     * {@code RangeUtils.POISONED_ITEMS} (RangeUtils.java:107-141): of the poisoned arrows and bolts only the
     * dragon ones are in it.
     */
    private static final int[] POISONED_ITEMS = {
        1122, 1135, 560, 1128, 1123, 1136, 559, 1129, 1124, 1137, 561, 1130, 1125, 1138, 562, 1131, 1126, 1139, 564, 1133, 1127, 1140, 563,
        1134, 1450, 1452, 1448,
    };

    /** {@code RangeUtils.ALLOWED_PROJECTILES} (RangeUtils.java:66-90): what each bow and crossbow fires. */
    private static final Map<Integer, int[]> ALLOWED;

    static {
        int[] basic = {11, 574, 638, 639};
        int[] steel = {640, 641};
        int[] mithril = {642, 643};
        int[] addy = {644, 645};
        int[] ice = {723};
        int[] rune = {646, 647};
        int[] dragon = {1449, 1450};
        int[] basicBolts = {190, 592, 786};
        int[] dragonBolts = {1451, 1452};
        ALLOWED = Map.ofEntries(
                Map.entry(189, basic), Map.entry(188, basic),
                Map.entry(649, cat(basic, steel)), Map.entry(648, cat(basic, steel)),
                Map.entry(651, cat(basic, steel, mithril)), Map.entry(650, cat(basic, steel, mithril)),
                Map.entry(653, cat(basic, steel, mithril, addy)), Map.entry(652, cat(basic, steel, mithril, addy)),
                Map.entry(655, cat(basic, steel, mithril, addy, ice)), Map.entry(654, cat(basic, steel, mithril, addy, rune, ice)),
                Map.entry(657, cat(basic, steel, mithril, addy, rune, ice)), Map.entry(656, cat(basic, steel, mithril, addy, rune, ice)),
                Map.entry(1454, cat(basic, steel, mithril, addy, rune, dragon, ice)),
                Map.entry(60, basicBolts), Map.entry(59, basicBolts), Map.entry(1453, cat(basicBolts, dragonBolts)));
    }

    private static int[] cat(int[]... sets) {
        return java.util.Arrays.stream(sets).flatMapToInt(java.util.Arrays::stream).toArray();
    }

    /** {@code ProjectileFailureReason}'s lines (ProjectileFailureReason.java:3-16); null for none. */
    private enum Failure {
        HANDLED_BY_PLUGIN(null),
        OUT_OF_AMMO("I've run out of ammo!"),
        BOLTS_TOO_POWERFUL("Your bolts are too powerful for your crossbow."),
        ARROWS_TOO_POWERFUL("Your arrows are too powerful for your Bow."),
        NOT_ENOUGH_AMMO_ARROWS("You don't have enough ammo in your quiver"),
        BOLTS_WONT_FIT_DRAGON_CROSSBOW("Your bolts will not fit in the dragon crossbow."),
        ARROWS_WONT_FIT_DRAGON_LONGBOW("Your arrows will not fit the dragon longbow."),
        CANT_FIRE_ARROWS_WITH_CROSSBOW("You can't fire arrows with a crossbow"),
        CANT_FIRE_BOLTS_WITH_BOW("You can't fire bolts with a bow"),
        CANT_GET_CLOSE_ENOUGH("I can't get close enough"),
        CANT_GET_CLEAR_SHOT("I can't get a clear shot from here"),
        NO_AMMO_EQUIPPED("you don't have any ammo equipped");

        final String text;

        Failure(String text) {
            this.text = text;
        }
    }

    /** {@code Player.checkAttack}, from the attack handler. */
    interface AttackCheck {
        boolean check(Player p, Mob target, boolean missile);
    }

    private final GameWorld world;
    private final Actions actions;
    private final Items items;
    private final Combat combat;
    private final Experience experience;
    private final Supplier<Triggers> triggers;
    private final AttackCheck checkAttack;
    private final boolean tab;
    private final int viewRange;

    Ranged(GameWorld world, Actions actions, Items items, Combat combat, Supplier<Triggers> triggers, AttackCheck checkAttack) {
        this.world = world;
        this.actions = actions;
        this.items = items;
        this.combat = combat;
        this.experience = new Experience(world);
        this.triggers = triggers;
        this.checkAttack = checkAttack;
        this.tab = world.config.custom().wantEquipmentTab();
        this.viewRange = world.config.client().viewDistance() * 8 - 1;
    }

    private static boolean contains(int[] a, int v) {
        for (int x : a) {
            if (x == v) {
                return true;
            }
        }
        return false;
    }

    /** {@code Player.getRangeEquip} (Player.java:1426-1449): the first bow or crossbow worn, -1 for none. */
    int rangeEquip(Player p) {
        if (tab) {
            for (Item i : p.equipment) {
                if (i != null && (contains(CROSSBOWS, i.id) || contains(BOWS, i.id))) {
                    return i.id;
                }
            }
        } else {
            for (Item i : p.inventory) {
                if (i.wielded && (contains(CROSSBOWS, i.id) || contains(BOWS, i.id))) {
                    return i.id;
                }
            }
        }
        return -1;
    }

    /**
     * {@code Player.getThrowingEquip} (Player.java:1451-1471): the first thrown weapon worn, -1 for none;
     * without the tab, a wielded item in the weapon slot while the worn weapon is a thrown one.
     */
    int throwingEquip(Player p) {
        if (tab) {
            for (Item i : p.equipment) {
                if (i != null && contains(THROWING_IDS, i.id)) {
                    return i.id;
                }
            }
        } else {
            for (Item i : p.inventory) {
                if (i.wielded && contains(THROWING_IDS, equippedWeapon(p)) && items.def(i.id).wornItemIndex() == 4) {
                    return i.id;
                }
            }
        }
        return -1;
    }

    /** {@code Player.getEquippedWeaponID} without the tab: the wielded item in the weapon slot, -1 for none. */
    private int equippedWeapon(Player p) {
        for (Item i : p.inventory) {
            if (i.wielded && items.def(i.id).wornItemIndex() == 4) {
                return i.id;
            }
        }
        return -1;
    }

    /** {@code Player.getProjectileRadius} (Player.java:3917-3921): a crossbow or short bow reaches a tile less. */
    private int projectileRadius(Player p) {
        int weaponId = rangeEquip(p);
        boolean shortRadius = contains(CROSSBOWS, weaponId) || contains(SHORT_BOWS, weaponId);
        return shortRadius ? DEFAULT_PROJECTILE_RADIUS - 1 : DEFAULT_PROJECTILE_RADIUS;
    }

    /** Whether the attack handler takes the ranged branch (AttackHandler.java:92). */
    boolean armed(Player p) {
        return rangeEquip(p) >= 0 || throwingEquip(p) >= 0;
    }

    /** The ranged branch of {@code AttackHandler.process} (AttackHandler.java:132-221). */
    void attack(Player p, Mob target) {
        if (!checkAttack.check(p, target, true)) {
            return;
        }
        actions.resetPath(p);
        int radius = projectileRadius(p);
        actions.following.set(p, target, radius, false, false);
        p.walkToAction = new WalkToAction.ToMob(actions.movement, p, target, radius, false, WalkToAction.Type.ATTACK) {
            @Override
            protected void run() {
                if (player.busy || player.inCombat()) {
                    return;
                }
                actions.following.reset(player);
                if (mob instanceof Player victim) {
                    Skulls.setSkulledOn(world, player, victim);
                    victim.trade.resetAll();
                    if (victim.menuHandler != null) {
                        actions.resetMenuHandler(victim);
                    }
                    if (victim.accessingBank) {
                        actions.resetBank(victim);
                    }
                    actions.resetShop(victim);
                }
                // Authentically the player always faced north-west.
                player.face(player.x + 1, player.y - 1);
                if (rangeEquip(player) > 0) {
                    Shooting existing = find(player, RangeEvent.class);
                    if (existing != null) {
                        existing.resume(mob);
                        player.rangeEvent = existing;
                        return;
                    }
                    RangeEvent e = new RangeEvent(player, mob);
                    player.rangeEvent = e;
                    world.events.add(e);
                } else {
                    Shooting existing = find(player, ThrowingEvent.class);
                    if (existing != null) {
                        existing.resume(mob);
                        player.throwingEvent = existing;
                        return;
                    }
                    ThrowingEvent e = new ThrowingEvent(player, mob);
                    player.throwingEvent = e;
                    world.events.add(e);
                }
            }
        };
    }

    /** The first event of the kind among the player's, a stopped one still in the store included. */
    private Shooting find(Player p, Class<? extends Shooting> kind) {
        for (GameEvent e : world.events.playerEvents(p)) {
            if (kind.isInstance(e)) {
                return (Shooting) e;
            }
        }
        return null;
    }

    /** What {@code RangeEvent} and {@code ThrowingEvent} share: the target, a re-target, a restart. */
    private abstract class Shooting extends GameEvent {

        Mob target;
        boolean deliveredFirstProjectile;

        Shooting(Player owner, String name, Mob target) {
            super(owner, name, Dedup.ONE_PER_MOB, 1);
            this.target = target;
        }

        /** {@code reTarget} on a new target, then {@code restart} (RangeEvent.java:54-65, ThrowingEvent.java:47-58). */
        void resume(Mob mob) {
            if (target != mob) {
                target = mob;
                setDelayTicks(2);
                long currentTick = world.tick();
                if (player().canRangeAgain > currentTick + 1) {
                    player().canRangeAgain = currentTick + 1;
                }
            }
            restart();
        }

        /** {@code player.withinRange(target)}: within {@code VIEW_DISTANCE * 8 - 1}. */
        boolean inView(Player p) {
            return Mob.withinRange(p.x, p.y, target.x, target.y, viewRange);
        }

        /** The plugin triggers before a shot: true when a plugin took it (RangeEvent.java:111-129). */
        boolean triggered(Player p) {
            if (target instanceof Player tp) {
                return triggers.get().handle(Triggers.Trigger.PLAYER_RANGE_PLAYER, p, tp);
            }
            return triggers.get().handle(Triggers.Trigger.PLAYER_RANGE_NPC, p, target);
        }
    }

    /** {@code RangeEvent} (event/rsc/impl/projectile/RangeEvent.java): a bow or crossbow's shots. */
    private final class RangeEvent extends Shooting {

        RangeEvent(Player owner, Mob target) {
            super(owner, "RangeEvent", target);
        }

        /** {@code RangeEvent.run} (RangeEvent.java:67-171). */
        @Override
        protected void run() {
            Player p = player();
            long currentTick = world.tick();
            if (p.canRangeAgain > currentTick) {
                return;
            }
            int weaponId = rangeEquip(p);
            if (weaponId == -1 || p.inCombat() || !p.loggedIn || Combat.hits(target) <= 0
                    || (target instanceof Player tp && (!tp.loggedIn || !checkAttack.check(p, tp, true))) || !inView(p)) {
                p.resetRange();
                return;
            }
            int radius = contains(CROSSBOWS, weaponId) || contains(SHORT_BOWS, weaponId) ? 4 : 5;
            if (!p.withinRange(target, radius)) {
                if (actions.movement.reach.nextStep(p.x, p.y, target) == null) {
                    reset(p, Failure.CANT_GET_CLOSE_ENOUGH);
                    return;
                }
                actions.movement.walkToEntity(p, target.x, target.y);
                return;
            }
            if (!p.walkQueue.isEmpty()) {
                actions.resetPath(p);
            }
            if (!actions.movement.reach.path(p.x, p.y, target.x, target.y)) {
                reset(p, Failure.CANT_GET_CLEAR_SHOT);
                return;
            }
            if (world.config.custom().wantRangedFacePlayer()) {
                p.face(target.x, target.y);
            } else {
                p.face(p.x + 1, p.y - 1);
            }
            if (target instanceof Player tp && prayer(tp, PROTECT_FROM_MISSILES)) {
                Items.message(p, "Player has a protection from missiles prayer active!");
                return;
            }
            if (triggered(p)) {
                reset(p, Failure.HANDLED_BY_PLUGIN);
                return;
            }
            boolean isCrossbow = contains(CROSSBOWS, weaponId);
            int ammoId = tab ? takeAmmoFromEquipment(p, weaponId, isCrossbow) : takeAmmoFromInventory(p, weaponId, isCrossbow);
            if (ammoId == -1) {
                combat.sound(p, "outofammo");
                reset(p, Failure.OUT_OF_AMMO);
                return;
            }
            boolean skillCape = rangedCape(p);
            int delay = 3;
            if (skillCape) {
                quest(p, "@gre@Your Ranged cape activates, letting you shoot two arrows at once!");
                delay = 1;
            }
            int damage = combat.rangedDamage(p, weaponId, ammoId, target, skillCape);
            if ((target.isPlayer() || world.config.retro().rangedGivesXpHit()) && damage > 0) {
                experience.award(p, RANGED, rangedHitExperience(p, target, damage), true, false);
            }
            applyDragonFireBreath(p, target, deliveredFirstProjectile);
            arrowLossAndDrop(p, target, damage, ammoId, false);
            applyPoison(p, target, contains(POISONED_ITEMS, ammoId));
            p.killType = KILL_RANGED;
            deliveredFirstProjectile = true;
            setDelayTicks(delay);
            p.canRangeAgain = world.tick() + delay;
            combat.sound(p, "shoot");
            combat.projectiles.fire(p, target, damage, 2, true);
        }

        /** {@code takeAmmoFromInventory} (RangeEvent.java:173-207): the first kind carried in the ammunition list's order. */
        @CheckResult
        private int takeAmmoFromInventory(Player p, int weaponId, boolean isCrossbow) {
            for (int ammoId : isCrossbow ? BOLT_IDS : ARROW_IDS) {
                if (lastIndexById(p, ammoId) == -1) {
                    continue;
                }
                if (!world.config.game().memberWorld() && ammoId != BRONZE_ARROWS && ammoId != CROSSBOW_BOLTS) {
                    reset(p, Failure.NOT_ENOUGH_AMMO_ARROWS);
                    return -1;
                }
                if (!isCrossbow && !canFire(weaponId, ammoId)) {
                    reset(p, Failure.ARROWS_TOO_POWERFUL);
                    return -1;
                }
                var _ = items.carriedRemove(p, ammoId, 1, false, true);
                return ammoId;
            }
            return -1;
        }

        /**
         * {@code takeAmmoFromEquipment} (RangeEvent.java:209-261): the ammunition slot. Its dragon crossbow and
         * longbow lines compare the ammunition's id with the weapons', so they never show.
         */
        @CheckResult
        private int takeAmmoFromEquipment(Player p, int weaponId, boolean isCrossbow) {
            Item ammo = p.equipment[SLOT_AMMO];
            if (ammo == null) {
                reset(p, Failure.NO_AMMO_EQUIPPED);
                return -1;
            }
            ItemDef def = items.def(ammo.id);
            if (def == null) {
                reset(p, Failure.NO_AMMO_EQUIPPED);
                return -1;
            }
            if (isCrossbow && def.wearableId() == WEARABLE_ARROWS_ID) {
                reset(p, Failure.CANT_FIRE_ARROWS_WITH_CROSSBOW);
                return -1;
            }
            if (!isCrossbow && def.wearableId() == WEARABLE_BOLTS_ID) {
                reset(p, Failure.CANT_FIRE_BOLTS_WITH_BOW);
                return -1;
            }
            int ammoId = ammo.id;
            if (!canFire(weaponId, ammoId)) {
                if (ammoId == DRAGON_BOLTS || ammoId == POISON_DRAGON_BOLTS) {
                    reset(p, Failure.BOLTS_TOO_POWERFUL);
                    return -1;
                }
                if (ammoId == DRAGON_CROSSBOW) {
                    reset(p, Failure.BOLTS_WONT_FIT_DRAGON_CROSSBOW);
                    return -1;
                }
                if (ammoId == DRAGON_LONGBOW) {
                    reset(p, Failure.ARROWS_WONT_FIT_DRAGON_LONGBOW);
                    return -1;
                }
                reset(p, Failure.ARROWS_TOO_POWERFUL);
                return -1;
            }
            var _ = items.equipmentRemove(p, ammo, 1, true);
            items.sendEquipmentSlot(p, SLOT_AMMO);
            return ammoId;
        }
    }

    /** {@code ThrowingEvent} (event/rsc/impl/projectile/ThrowingEvent.java): thrown knives, darts and spears. */
    private final class ThrowingEvent extends Shooting {

        ThrowingEvent(Player owner, Mob target) {
            super(owner, "ThrowingEvent", target);
        }

        /** {@code canReach} (ThrowingEvent.java:64-72): three tiles, four for a dart. */
        private boolean canReach(Player p) {
            int radius = contains(THROWING_DARTS, throwingEquip(p)) ? 4 : 3;
            return p.withinRange(target, radius);
        }

        /** {@code ThrowingEvent.run} (ThrowingEvent.java:74-222). */
        @Override
        protected void run() {
            Player p = player();
            long currentTick = world.tick();
            if (p.canRangeAgain > currentTick) {
                return;
            }
            int throwingId = throwingEquip(p);
            if (!p.loggedIn || p.inCombat() || (target instanceof Player tp && !tp.loggedIn) || Combat.hits(target) <= 0
                    || !checkAttack.check(p, target, true) || !inView(p)) {
                p.resetRange();
                return;
            }
            if (!canReach(p)) {
                actions.movement.walkToEntity(p, target.x, target.y);
                if (actions.movement.reach.nextStep(p.x, p.y, target) == null && throwingId != -1) {
                    Items.message(p, "I can't get close enough");
                    p.resetRange();
                }
                return;
            }
            actions.resetPath(p);
            if (!actions.movement.reach.path(p.x, p.y, target.x, target.y)) {
                Items.message(p, "I can't get a clear shot from here");
                p.resetRange();
                return;
            }
            // Authentically the player always faced north-west.
            p.face(p.x + 1, p.y - 1);
            if (target instanceof Player tp && prayer(tp, PROTECT_FROM_MISSILES)) {
                Items.message(p, "Player has a protection from missiles prayer active!");
                return;
            }
            if (triggered(p)) {
                p.resetRange();
                return;
            }
            if (throwingId == -1) {
                combat.sound(p, "outofammo");
                Items.message(p, Failure.OUT_OF_AMMO.text);
                p.resetRange();
                return;
            }
            if (tab) {
                int slot = Items.equipmentSlotOf(p, throwingId);
                if (slot < 0 || p.equipment[slot] == null) {
                    return;
                }
                var _ = items.equipmentRemove(p, p.equipment[slot], 1, true);
            } else {
                if (lastIndexById(p, throwingId) < 0) {
                    return;
                }
                var _ = items.carriedRemove(p, throwingId, 1, false, true);
            }
            boolean skillCape = rangedCape(p);
            int delay = 3;
            if (skillCape) {
                quest(p, "@gre@Your Ranged cape activates, letting you shoot two arrows at once!");
                delay = 1;
            }
            int damage = combat.rangedDamage(p, throwingId, throwingId, target, skillCape);
            applyDragonFireBreath(p, target, deliveredFirstProjectile);
            if ((target.isPlayer() || world.config.retro().rangedGivesXpHit()) && damage > 0) {
                experience.award(p, RANGED, rangedHitExperience(p, target, damage), true, false);
            }
            arrowLossAndDrop(p, target, damage, throwingId, true);
            combat.sound(p, "shoot");
            applyPoison(p, target, items.def(throwingId).name().toLowerCase().contains("poison"));
            setDelayTicks(delay);
            p.canRangeAgain = world.tick() + delay;
            p.killType = KILL_RANGED;
            combat.projectiles.fire(p, target, damage, 2, true);
            deliveredFirstProjectile = true;
        }
    }

    /** {@code RangeEvent.reset} (RangeEvent.java:263-271): the reason's line, if any, then {@code resetRange}. */
    private static void reset(Player p, Failure reason) {
        if (reason.text != null) {
            Items.message(p, reason.text);
        }
        p.resetRange();
    }

    /** {@code Inventory.getLastIndexById(id)}: either notedness (Inventory.java:624-638). */
    private static int lastIndexById(Player p, int id) {
        for (int i = p.inventory.size() - 1; i >= 0; i--) {
            if (p.inventory.get(i).id == id) {
                return i;
            }
        }
        return -1;
    }

    /** {@code RangeUtils.canFire} (RangeUtils.java:228-231). */
    private static boolean canFire(int weaponId, int arrowId) {
        int[] allowed = ALLOWED.get(weaponId);
        return allowed != null && contains(allowed, arrowId);
    }

    private static boolean prayer(Player p, int id) {
        return id < p.prayers.length && p.prayers[id];
    }

    private static void quest(Player p, String text) {
        p.send(new Outbound.ServerMessage(0, 3, text));
    }

    private Stream stream(String purpose, Player p) {
        return world.streams.stream(purpose, p.usernameHash);
    }

    /**
     * {@code SkillCapes.shouldActivate(player, RANGED_CAPE)} (SkillCapes.java:27-59, :161-167): on
     * custom-sprite worlds without OpenPK points, worn, one U[1,99] roll on ({@code cape-ranged}, wearer)
     * every shot, 10 of 99.
     */
    private boolean rangedCape(Player p) {
        if (!world.config.custom().wantCustomSprites() || world.config.custom().wantOpenpkPoints()) {
            return false;
        }
        if (!items.hasEquipped(p, RANGED_CAPE)) {
            return false;
        }
        return (int) (stream("cape-ranged", p).nextDouble() * 99) + 1 <= 10;
    }

    /**
     * {@code Formulae.rangedHitExperience} (Formulae.java:256-276): a third of sixteen a hit point, the
     * hits the target had left capping the damage; its rounding one draw on ({@code ranged-xp}, shooter)
     * unless the sum divides by twelve.
     */
    private int rangedHitExperience(Player p, Mob target, int damage) {
        if (target.isNpc() && !world.config.retro().rangedGivesXpHit()) {
            return 0;
        }
        int constrainedDmg = Math.min(Combat.hits(target), damage);
        int totalXp = 16 * constrainedDmg;
        int baseXp = totalXp / 3;
        int remainder = totalXp % 12;
        if (remainder == 0) {
            return baseXp;
        }
        boolean zero = stream("ranged-xp", p).nextInt(3) == 0;
        if (remainder <= 6) {
            return baseXp + (zero ? 1 : 0);
        }
        return baseXp + (zero ? 0 : 1);
    }

    /** {@code RangeUtils.applyDragonFireBreath} (RangeUtils.java:156-183): only at a shooting's first projectile. */
    private void applyDragonFireBreath(Player p, Mob target, boolean deliveredFirstProjectile) {
        if (target instanceof Npc npc && !deliveredFirstProjectile) {
            combat.breatheAtShooter(p, npc);
        }
    }

    /**
     * {@code RangeUtils.handleArrowLossAndDrop} (RangeUtils.java:185-205) and its thrown form
     * (ThrowingEvent.java:187-199): {@code Formulae.loseArrow}, one U[0,6] draw on ({@code ammo-drop},
     * shooter), drops the ammunition at the target's tile 6 times in 7; onto a stack of it there the
     * shooter can see, except a thrown item that does not stack.
     */
    private void arrowLossAndDrop(Player p, Mob target, int damage, int id, boolean thrown) {
        if (stream("ammo-drop", p).nextInt(7) == 0) {
            return;
        }
        GroundItem onFloor = fastrsc.server.view.ViewUpdater.visibleGroundItem(world, target, p, id, target.x, target.y);
        if (ringOfAvarice(p, id)) {
            return;
        }
        if (onFloor == null || thrown && !items.def(onFloor.id).isStackable()) {
            world.left(world.dropItem(id, 1, false, p, target.x, target.y, false, 200), p, fastrsc.server.audit.AuditLog.AMMUNITION);
        } else {
            onFloor.amount += 1;
            world.ground.touched(onFloor);
            world.audit.side(p, fastrsc.server.audit.AuditLog.INVENTORY, id, false, -1, fastrsc.server.audit.AuditLog.AMMUNITION, world.audit.number(onFloor));
        }
    }

    /**
     * {@code DropTable.handleRingOfAvarice} (DropTable.java:241-264) for one piece of ammunition: worn, a stackable
     * one goes onto the inventory where it holds the id, else onto the same item worn in the equipment tab (no update
     * sent), else into a free slot; a full inventory gets the line and the ammunition falls.
     */
    @CheckResult
    private boolean ringOfAvarice(Player p, int id) {
        if (!items.hasEquipped(p, RING_OF_AVARICE) || !items.def(id).isStackable()) {
            return false;
        }
        for (fastrsc.server.model.player.Item carried : p.inventory) {
            if (carried.id == id) {
                // Onto the stack carried; one only noted wants a slot, and a full inventory drops it, as upstream
                // (DropTable.java:247).
                var _ = items.inventoryAdd(p, id, 1, false, true);
                return true;
            }
        }
        if (world.config.custom().wantEquipmentTab()) {
            int slot = Items.equipmentSlotOf(p, id);
            if (slot != -1) {
                p.equipment[slot].setAmount(p.equipment[slot].amount + 1);
                world.audit.moved(p, fastrsc.server.audit.AuditLog.EQUIPMENT, id, false, 1);
                return true;
            }
        }
        if (Player.INVENTORY_SIZE - p.inventory.size() > 0) {
            var _ = items.inventoryAdd(p, id, 1, false, true);
            return true;
        }
        Items.message(p, "Your ring of Avarice tried to activate, but your inventory was full.");
        return false;
    }

    /**
     * {@code RangeUtils.applyPoison} (RangeUtils.java:211-226) and the thrown form (ThrowingEvent.java:
     * 201-214): a player hit 1 in 8, an NPC under 10 poison 1 in 50 where NPCs can be poisoned, each draw on
     * ({@code poison-proc}, shooter).
     */
    private void applyPoison(Player p, Mob target, boolean poisoned) {
        if (poisoned && target.isPlayer() && stream("poison-proc", p).nextInt(8) == 0) {
            poisonTarget(p, target, 20);
        }
        if (world.config.custom().wantPoisonNpcs() && poisoned && target.isNpc()
                && fastrsc.server.combat.Poison.currentPower(target) < 10 && stream("poison-proc", p).nextInt(50) == 0) {
            poisonTarget(p, target, 60);
        }
    }

    /** {@code RangeUtils.poisonTarget} (RangeUtils.java:143-154): no antidote test; the shooter told of an NPC. */
    private void poisonTarget(Player p, Mob target, int power) {
        target.poisonDamage = power;
        combat.poison.start(target);
        if (target instanceof fastrsc.server.model.Npc n && world.config.custom().wantPoisonNpcs()) {
            Items.message(p, "@gr3@You @gr2@have @gr1@poisioned @gr2@the " + n.def.name() + "!");
        }
    }
}
