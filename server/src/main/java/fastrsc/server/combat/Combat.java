package fastrsc.server.combat;

import fastrsc.server.action.Actions;
import fastrsc.server.event.GameEvent;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.Mob;
import fastrsc.server.model.Npc;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;
import fastrsc.server.rng.Stream;
import java.util.function.IntFunction;

/**
 * Melee combat: {@code Mob.startCombat} (Mob.java:726-822), the {@code CombatEvent} that swings its
 * rounds in the event phase (event/rsc/impl/combat/CombatEvent.java), the damage and its update, and
 * the reset; ranged damage and projectiles ({@link Projectiles}).
 */
public final class Combat {

    static final String MELEE_ACCURACY = "melee-accuracy";
    static final String MELEE_DAMAGE = "melee-damage";
    static final String RANGED_ACCURACY = "ranged-accuracy";
    static final String RANGED_DAMAGE = "ranged-damage";
    static final String POISON_PROC = "poison-proc";
    static final String COMBAT_SCRIPT = "combat-script:";

    static final int ATTACK = 0;
    static final int DEFENSE = 1;
    static final int STRENGTH = 2;
    static final int HITS = 3;
    /** {@code Skill.HITS}, for the spells outside this package. */
    public static final int HITS_SKILL = HITS;
    static final int RANGED = 4;
    /** {@code Skill.PRAYER} on a world with one prayer skill. */
    static final int PRAYER = 5;
    /** {@code Skills.CONTROLLED_MODE} and the rest (constants/Skills.java:22). */
    private static final int CONTROLLED_MODE = 0;
    private static final int AGGRESSIVE_MODE = 1;
    private static final int ACCURATE_MODE = 2;
    private static final int DEFENSIVE_MODE = 3;
    /** {@code NpcId.DRAGON}, {@code KING_BLACK_DRAGON}; {@code ItemId.ANTI_DRAGON_BREATH_SHIELD}. */
    private static final int DRAGON = 196;
    private static final int KING_BLACK_DRAGON = 477;
    private static final int ANTI_DRAGON_BREATH_SHIELD = 420;
    /** {@code Prayers.PARALYZE_MONSTER}. */
    private static final int PARALYZE_MONSTER = 12;
    /** {@code ItemId.RING_OF_RECOIL}, {@code RING_OF_LIFE}. */
    private static final int RING_OF_RECOIL = 1314;
    private static final int RING_OF_LIFE = 1317;
    /** {@code Constants.GLORY_TELEPORT_LIMIT}. */
    private static final int GLORY_TELEPORT_LIMIT = 30;

    /** What the combat reads of a player's gear and sends it, from the server's other parts. */
    public interface Gear {
        boolean equipped(Player p, int id);

        /** Aim, power and armour points ({@code Player.getWeaponAimPoints} and the rest, Player.java:1618-1633). */
        int[] points(Player p);

        /** The worn weapon's catalog id, -1 for none. */
        int weapon(Player p);
    }

    final GameWorld world;
    final Actions actions;
    private final Gear gear;
    private final IntFunction<Player> byIndex;
    private final boolean testCapability;
    final CombatFormula formula;
    private final OsrsCombatFormula osrs;
    /** Ranged and magic hits in flight. */
    public final Projectiles projectiles;
    /** NPCs ranging. */
    public final NpcRanging npcRanging;
    /** Poison events. */
    public final Poison poison;
    private final fastrsc.server.player.Experience experience;
    /** What a death does, set by the server once its parts exist. */
    public Deaths deaths;

    /** {@code onDeath}'s callee: {@code killedBy} on the dead mob. */
    public interface Deaths {
        void killed(Mob killed, Mob killer);
    }

    public Combat(GameWorld world, Actions actions, Gear gear, IntFunction<Player> byIndex, boolean testCapability) {
        this.world = world;
        this.actions = actions;
        this.gear = gear;
        this.byIndex = byIndex;
        this.testCapability = testCapability;
        CombatFormula.Points points = new CombatFormula.Points() {
            public int aim(Mob m) {
                return m instanceof Player p ? gear.points(p)[0] : 0;
            }

            public int power(Mob m) {
                return m instanceof Player p ? gear.points(p)[1] : 0;
            }

            public int armour(Mob m) {
                return m instanceof Player p ? gear.points(p)[2] : 0;
            }
        };
        this.formula = new CombatFormula(this, points);
        this.osrs = new OsrsCombatFormula(this, points);
        this.projectiles = new Projectiles(this);
        this.npcRanging = new NpcRanging(this);
        this.poison = new Poison(this);
        this.experience = new fastrsc.server.player.Experience(world);
    }

    /** {@code RangeUtils.doRangedDamage} (RangeUtils.java:233-239): the bow's aim, the ammunition's power. */
    public int rangedDamage(Mob attacker, int bowId, int arrowId, Mob victim, boolean skillCape) {
        if (world.config.game().osrsCombatRanged()) {
            return osrs.rangedDamage(attacker, bowId, arrowId, victim, skillCape);
        }
        return formula.doRangedDamage(attacker, bowId, arrowId, victim, skillCape);
    }

    /** A combat stream: a player's under the bare purpose, an NPC's under {@code purpose@npc} (rng-streams §3). */
    Stream stream(String purpose, Mob m) {
        if (m instanceof Player p) {
            return world.streams.stream(purpose, p.usernameHash);
        }
        return world.streams.stream(purpose + "@npc", ((Npc) m).index);
    }

    static final int ATTACK_CAPE = 1374;
    static final int STRENGTH_CAPE = 1381;
    static final int DEFENSE_CAPE = 1519;

    /**
     * {@code SkillCapes.shouldActivate} (SkillCapes.java:27-59): on custom-sprite worlds without OpenPK
     * points, worn, one U[1,99] roll on the cape's stream (SkillCapes.java:249-251), at most {@code chance}.
     */
    boolean cape(Player p, int capeId, String stream, int chance) {
        if (!world.config.custom().wantCustomSprites() || world.config.custom().wantOpenpkPoints()) {
            return false;
        }
        if (!gear.equipped(p, capeId)) {
            return false;
        }
        return (int) (stream(stream, p).nextDouble() * 99) + 1 <= chance;
    }


    /** {@code MessageType.QUEST}. */
    static final int QUEST = 3;

    public static void message(Player p, String text) {
        p.send(new Outbound.ServerMessage(0, 0, text));
    }

    /** {@code Skills.setLevel(skill, level)}. */
    void setLevel(Player p, int skill, int level) {
        fastrsc.server.player.Experience.setLevel(world, p, skill, level);
    }

    /**
     * {@code Mob.damage} for a player (Mob.java:910-926): hits down, SEND_STAT from the level's change and
     * again after it, the damage shown. Hits run out kill the player, whose hits are left as they were for
     * the death to restore; the damage is still shown, past the death's flag reset.
     */
    public void damage(Player p, int damage) {
        int newHp = p.level[HITS] - damage;
        if (newHp <= 0) {
            deaths.killed(p, p.opponent);
        } else {
            setLevel(p, HITS, newHp);
        }
        p.send(new Outbound.Stat(HITS, p.level[HITS], p.maxLevel[HITS], p.xp[HITS]));
        p.damageUpdate = damage;
    }

    /** {@code Mob.damage} for an NPC (Mob.java:910-926): hits down, or a death with its hits left as they were. */
    public void damage(Npc n, int damage) {
        int newHp = n.level[HITS] - damage;
        if (newHp <= 0) {
            deaths.killed(n, n.opponent);
        } else {
            n.level[HITS] = newHp;
        }
        n.damageUpdate = damage;
    }

    /**
     * The breath of the dragon and the King Black Dragon at a player who shoots or casts at them
     * ({@code RangeUtils.applyDragonFireBreath}, RangeUtils.java:156-183; SpellHandler.java:1431-1456): a
     * fifth of the hits left, a tenth or a twenty-fifth behind the shield; the King Black Dragon also
     * takes ranged levels.
     */
    public void breatheAtShooter(Player p, Npc npc) {
        if (npc.id != DRAGON && npc.id != KING_BLACK_DRAGON) {
            return;
        }
        p.send(new Outbound.ServerMessage(0, QUEST, "The dragon breathes fire at you"));
        int percentage = 20;
        boolean shield = gearEquipped(p, ANTI_DRAGON_BREATH_SHIELD);
        if (shield) {
            percentage = npc.id == DRAGON ? 10 : 4;
            p.send(new Outbound.ServerMessage(0, QUEST, "Your shield prevents some of the damage from the flames"));
        }
        damage(p, (int) Math.floor(p.level[HITS] * percentage / 100.0));
        // a deliberate deviation (design §2, U229): the levels Jagex's breath lowers here, each by a share of its current
        // level rounded down, as the recordings show: at the King Black Dragon, without the shield defence, attack and
        // strength by 2% and ranged by half, behind it prayer by 96% and ranged by 30%; at Elvarg behind it prayer by 80%.
        // Upstream lowers the King Black Dragon's ranged levels by a share of their maximum (RangeUtils.java:177-180,
        // SpellHandler.java:1454-1457, Formulae.java:620-646) and nothing else.
        if (npc.id == KING_BLACK_DRAGON) {
            if (!shield) {
                for (int stat : new int[] {DEFENSE, ATTACK, STRENGTH}) {
                    DragonBreath.lower(this, p, stat, 2);
                }
            } else {
                DragonBreath.lower(this, p, PRAYER, 96);
            }
            DragonBreath.lower(this, p, RANGED, shield ? 30 : 50);
        } else if (shield) {
            DragonBreath.lower(this, p, PRAYER, 80);
        }
    }

    /** {@code Formulae.getLevelsToReduceAttackKBD} (Formulae.java:620-646): the King Black Dragon's drain, on the ranged levels. */
    public static int levelsToReduceAttackKbd(Player p) {
        int currLvl = p.level[RANGED];
        int maxLvl = p.maxLevel[RANGED];
        int ratio = currLvl * 100 / maxLvl;
        if (currLvl <= 3) {
            return 0;
        }
        if (ratio >= 81) {
            return (int) (maxLvl * 0.3);
        } else if (ratio >= 61) {
            return (int) (maxLvl * 0.2);
        } else if (ratio >= 41) {
            return (int) (maxLvl * 0.15);
        } else if (ratio >= 31) {
            return (int) (maxLvl * 0.1);
        } else if (ratio >= 21) {
            return (int) (maxLvl * 0.075);
        } else if (ratio >= 16) {
            return (int) (maxLvl * 0.05);
        } else if (ratio >= 11) {
            return (int) (maxLvl * 0.025);
        }
        return 1;
    }

    /** {@code ActionSender.sendSound}: members worlds only (ActionSender.java:1343-1352). */
    public void sound(Player p, String name) {
        if (world.config.game().memberWorld()) {
            p.send(new Outbound.PlaySound(name));
        }
    }

    public static int hits(Mob m) {
        return m instanceof Player p ? p.level[HITS] : ((Npc) m).level[HITS];
    }

    static int maxHits(Mob m) {
        return m instanceof Player p ? p.maxLevel[HITS] : ((Npc) m).maxLevel[HITS];
    }

    static void subtractHits(Mob m, int amount) {
        int[] level = m instanceof Player p ? p.level : ((Npc) m).level;
        level[HITS] = Math.max(0, level[HITS] - amount);
    }

    /** {@code Mob.resetCombatEvent} (Mob.java:824-828). */
    public void resetCombatEvent(Mob m) {
        if (m.combatEvent instanceof CombatEvent e) {
            e.resetCombat();
        }
    }

    /** {@code Mob.startCombat} (Mob.java:726-822). The under-attack maps only feed plugins, so they are not kept. */
    public void startCombat(Mob attacker, Mob victim) {
        if (attacker.inCombat() || victim.inCombat()) {
            return;
        }
        boolean gotUnderAttack = false;
        if (attacker instanceof Player p) {
            actions.resetAll(p);
        }
        actions.movement.resetPath(attacker);
        actions.movement.resetPath(victim);
        // Mob.java:745-748: an NPC's ranging stops too; a player's stops with its resetAll.
        if (attacker instanceof Npc an) {
            an.resetRange();
        }
        if (victim instanceof Npc vn) {
            vn.resetRange();
        }
        int victimSprite = 8;
        int ourSprite = 9;
        if (attacker.isNpc()) {
            victimSprite = 9;
            ourSprite = 8;
        }
        victim.setSprite(victimSprite);
        victim.opponent = attacker;
        victim.combatTimer = world.gameTime();
        if (victim instanceof Player pv) {
            if (attacker instanceof Player pa) {
                fastrsc.server.player.Skulls.setSkulledOn(world, pa, pv);
            }
            actions.resetAll(pv);
            gotUnderAttack = true;
            if (pv.sleeping) {
                // Mob.java:771-774: woken, its fatigue left as it was, and told so again.
                world.sleep.wakeUp(pv, false, false);
                pv.send(new fastrsc.server.protocol.Outbound.Fatigue(pv.fatigue));
            }
        } else {
            gotUnderAttack = true;
        }
        actions.movement.setLocation(attacker, victim.x, victim.y);
        attacker.setSprite(ourSprite);
        attacker.opponent = victim;
        attacker.combatTimer = world.gameTime();
        if (victim instanceof Player pv && attacker instanceof Npc n) {
            Actions.setInteractions(n, pv, Npc.Interaction.NPC_ATTACK);
        }
        CombatEvent e = new CombatEvent(attacker, victim);
        attacker.combatEvent = e;
        victim.combatEvent = e;
        world.events.add(e);
        if (gotUnderAttack && victim instanceof Player pv) {
            message(pv, "You are under attack!");
            sound(pv, "underattack");
        }
    }

    /**
     * The duel's fight (PlayerDuelHandler.java:298-304): both duels active, then a combat event with no
     * {@code startCombat}, whose sprites, opponents and timers the duel has set.
     */
    public void startDuelFight(Player attacker, Player opponent) {
        attacker.duel.active = true;
        opponent.duel.active = true;
        CombatEvent e = new CombatEvent(attacker, opponent);
        attacker.combatEvent = e;
        opponent.combatEvent = e;
        world.events.add(e);
    }

    /** {@code CombatEvent}: an event of no mob's, so it runs in the event phase, every combat its own. */
    public final class CombatEvent extends GameEvent {

        private final Mob attacker;
        private final Mob defender;
        private int roundNumber;
        private boolean forceTwoTickRounds;

        /** {@code CombatEvent(world, attacker, defender)} (CombatEvent.java:32-83). */
        CombatEvent(Mob attacker, Mob defender) {
            super(null, "CombatEvent", Dedup.ONE_PER_MOB, 0);
            this.attacker = attacker;
            this.defender = defender;
            attacker.ranAwayTimer = 0;
            defender.ranAwayTimer = 0;
            if (attacker.isNpc() && defender.isPlayer()) {
                forceTwoTickRounds = true;
            }
            if (attacker.isPlayer() && defender.isPlayer()) {
                // A duel is always 2-2; else the PID order decides (CombatEvent.java:43-73).
                forceTwoTickRounds = ((Player) attacker).duel.dueling() || attackerFirstInPid((Player) attacker, (Player) defender);
            }
            CombatScripts.onStart(Combat.this, attacker, defender);
            if (attacker instanceof Npc n) {
                n.executedAggroScript = false;
            } else if (defender instanceof Npc n) {
                n.executedAggroScript = false;
            }
        }

        /** Rounds go 2-2 when the attacker comes first in the order players are processed (CombatEvent.java:47-73). */
        private boolean attackerFirstInPid(Player a, Player d) {
            if (world.shufflePidOrder.getAsBoolean()) {
                for (int pid : world.pid.order()) {
                    Player p = byIndex.apply(pid);
                    if (p == a) {
                        return true;
                    }
                    if (p == d) {
                        return false;
                    }
                }
                return false;
            }
            for (int i = 0; i < 2000; i++) {
                Player p = byIndex.apply(i);
                if (p == a) {
                    return true;
                }
                if (p == d) {
                    return false;
                }
            }
            return false;
        }

        /**
         * {@code CombatEvent.run} (CombatEvent.java:141-214): the attacker swings on even rounds, then
         * three ticks pass; the defender on odd ones, then one; two each when an NPC attacks a player.
         */
        @Override
        protected void run() {
            Mob hitter;
            Mob target;
            int delay;
            if (roundNumber++ % 2 == 0) {
                hitter = attacker;
                target = defender;
                delay = 3;
            } else {
                hitter = defender;
                target = attacker;
                delay = 1;
            }
            if (forceTwoTickRounds) {
                delay = 2;
            }
            setDelayTicks(delay);
            if (!combatCanContinue()) {
                hitter.combatState = Mob.CombatState.ERROR;
                target.combatState = Mob.CombatState.ERROR;
                resetCombat();
                return;
            }
            // The poison test draws last in its chain, so only a player hitter with a poisoned weapon draws.
            if (hitter instanceof Player p && world.config.custom().wantPoisonNpcs() && CombatScripts.poisonedWeapon(Combat.this, p)
                    && Poison.currentPower(target) < 10 && 1 + stream(POISON_PROC, hitter).nextInt(50) == 1) {
                target.poisonDamage = 60;
                poison.start(target);
                if (!(target instanceof Npc tn)) {
                    // The cast to Npc for the line throws after the poison is on, and GameTickEvent.call stops the
                    // combat event with nothing reset (CombatEvent.java:170-174, GameTickEvent.java:57-65).
                    throw new ClassCastException("a Player is not an Npc (CombatEvent.java:173)");
                }
                message(p, "@gr3@You @gr2@have @gr1@poisioned @gr2@the " + tn.def.name() + "!");
            }
            if (hitter instanceof Npc n && NpcRetreats.shouldRetreat(world, n) && target.hitsMade >= 3) {
                retreat.accept(n);
                return;
            }
            // CombatEvent.java:183-188.
            int damage = world.config.game().osrsCombatMelee() ? osrs.meleeDamage(hitter, target) : formula.doMeleeDamage(hitter, target);
            inflictDamage(hitter, target, damage, roundNumber);
            if (target instanceof Player pt && gear.equipped(pt, RING_OF_RECOIL)) {
                recoil(pt, hitter, damage);
            }
        }

        /**
         * The ring of recoil (CombatEvent.java:191-211): a tenth of the round's damage, plus one for a hit,
         * back on the hitter; its "ringofrecoil" cache key counts what it has sent, and the ring shatters at
         * {@code ring_of_recoil_limit}, sending only what is left of it.
         */
        private void recoil(Player p, Mob hitter, int damage) {
            int reflected = damage / 10 + (damage > 0 ? 1 : 0);
            if (reflected == 0) {
                return;
            }
            int limit = world.config.game().ringOfRecoilLimit();
            if (p.cache.containsKey("ringofrecoil")) {
                int sent = p.cacheInt("ringofrecoil", 0);
                if (limit - sent <= reflected) {
                    reflected = limit - sent;
                    p.cache.remove("ringofrecoil");
                    shatter.accept(p, RING_OF_RECOIL);
                } else {
                    p.cache.put("ringofrecoil", sent + reflected);
                }
            } else {
                p.cache.put("ringofrecoil", reflected);
                message(p, "You start a new ring of recoil");
            }
            inflictDamage(p, hitter, reflected, roundNumber);
        }

        /** {@code combatCanContinue} (CombatEvent.java:366-377). */
        private boolean combatCanContinue() {
            boolean removed = attacker.removed || defender.removed;
            boolean onTile = attacker.x == defender.x && attacker.y == defender.y;
            if (defender.isNpc() && attacker.isNpc()) {
                return !removed && onTile && running();
            }
            boolean loggedIn = (attacker instanceof Player a && a.loggedIn) || (defender instanceof Player d && d.loggedIn);
            boolean respawning = (attacker instanceof Npc a && a.respawning) || (defender instanceof Npc d && d.respawning);
            return loggedIn && !removed && !respawning && onTile && running();
        }

        /** {@code CombatEvent.resetCombat} (CombatEvent.java:311-364). */
        public void resetCombat() {
            if (running()) {
                for (Mob m : new Mob[] {defender, attacker}) {
                    if (m instanceof Player p) {
                        actions.resetAll(p);
                    }
                    m.opponent = null;
                    m.combatEvent = null;
                    m.hitsMade = 0;
                    m.setSprite(4);
                    m.combatTimer = world.gameTime();
                    m.face(m.x, m.y - 1);
                }
            } else {
                for (Mob m : new Mob[] {defender, attacker}) {
                    m.opponent = null;
                    m.combatEvent = null;
                    m.hitsMade = 0;
                    if (m.sprite > 7) {
                        m.setSprite(4);
                        m.face(m.x, m.y - 1);
                    }
                }
            }
            stop();
        }

        public Mob attacker() {
            return attacker;
        }

        public Mob defender() {
            return defender;
        }
    }

    /** The NPC behaviour's retreat, set by the NPC phase. */
    public java.util.function.Consumer<Npc> retreat = n -> {
        throw new fastrsc.server.Unreachable("the NPC phase sets the retreat as it is made; only a Combat alone in a test has none");
    };

    /** {@code CombatEvent.inflictDamage} (CombatEvent.java:225-286). */
    private void inflictDamage(Mob hitter, Mob target, int damage, int round) {
        hitDebug(hitter, target, damage, round);
        hitter.hitsMade++;
        if (target instanceof Player tp) {
            CombatScripts.sideEffects(this, hitter, target);
            if (hitter.isNpc()) {
                if (prayer(tp, PARALYZE_MONSTER)) {
                    return;
                }
                CombatScripts.onHit(this, hitter, target);
            }
        }
        int lastHits = hits(target);
        subtractHits(target, damage);
        target.damageUpdate = damage;
        // The clamp to the hits the NPC had reaches the sounds below too (CombatEvent.java:249-253).
        if (target instanceof Npc n && hitter instanceof Player hp) {
            damage = Math.min(damage, lastHits);
            n.addCombatDamage(hp.usernameHash, damage);
        }
        // The sound, then the party (CombatEvent.java:256-264).
        if (target instanceof Player tp) {
            sound(tp, combatSound(hitter, damage > 0));
            fastrsc.server.player.Parties.update(world, tp);
        }
        if (hitter instanceof Player hp) {
            sound(hp, combatSound(target, damage > 0));
            fastrsc.server.player.Parties.update(world, hp);
        }
        if (hits(target) > 0) {
            boolean ringOfLife = target instanceof Player tp && !tp.duel.active && checkRingOfLife(tp, hitter);
            if (target.isNpc() || ringOfLife) {
                CombatScripts.onHit(this, hitter, target);
            }
        } else {
            onDeath(target, hitter);
        }
    }

    /**
     * {@code Player.checkRingOfLife} (Player.java:3887-3907): worn out of the wilderness or up to level 30 of
     * it, at a tenth of the hits or under, both fights and shootings ended, the wearer at the respawn point and
     * the ring shattered.
     */
    public boolean checkRingOfLife(Player p, Mob hitter) {
        if (!gear.equipped(p, RING_OF_LIFE)) {
            return false;
        }
        int wild = fastrsc.server.npc.NpcAi.wildernessLevel(p.x, p.y);
        if (wild > 0 && wild > GLORY_TELEPORT_LIMIT) {
            return false;
        }
        if ((float) p.level[HITS] / (float) p.maxLevel[HITS] > 0.1f) {
            return false;
        }
        // Each fight is reset whatever its mobs' sprites: one turned away by a use on it is out of inCombat with its
        // fight still running (Player.java:3892-3896, Mob.java:824-828).
        resetCombatEvent(p);
        p.resetRange();
        actions.resetAll(p);
        resetCombatEvent(hitter);
        hitter.resetRange();
        if (hitter instanceof Player hp) {
            actions.resetAll(hp);
        }
        // Player.teleport(x, y, false): out of combat by now (Player.java:2932-2950).
        fastrsc.server.player.Walking.morphWalk(world, p, world.config.custom().respawnLocationX(), world.config.custom().respawnLocationY());
        p.appearanceChanged = true;
        p.teleporting = true;
        p.lastMoved = world.gameTime();
        p.warnedToMove = false;
        p.x = world.config.custom().respawnLocationX();
        p.y = world.config.custom().respawnLocationY();
        world.regions.moved(p);
        actions.resetPath(p);
        p.send(new Outbound.WorldInfo(p.index, 2304, 1776, p.y / 944, 944));
        message(p, "Your ring of Life shines brightly");
        shatter.accept(p, RING_OF_LIFE);
        return true;
    }

    /** {@code CarriedItems.shatter}, set by the server. */
    public java.util.function.BiConsumer<Player, Integer> shatter = (p, id) -> {
        throw new fastrsc.server.Unreachable("the server sets the shatter at boot; only a Combat alone in a test has none");
    };

    /** {@code CombatEvent.onDeath} (CombatEvent.java:85-139). */
    private void onDeath(Mob killed, Mob killer) {
        killed.combatState = Mob.CombatState.LOST;
        killer.combatState = Mob.CombatState.WON;
        if (killed instanceof Player dead && killer instanceof Player pk) {
            // Formulae.combatExperience of a player: its combat level plus ten (Formulae.java:236-242), by style.
            int[] dist = new int[HITS + 1];
            int exp = fastrsc.server.view.ViewUpdater.combatLevel(world, dead) + 10;
            switch (pk.combatStyle) {
                case CONTROLLED_MODE -> {
                    dist[ATTACK] = 1;
                    dist[DEFENSE] = 1;
                    dist[STRENGTH] = 1;
                }
                case AGGRESSIVE_MODE -> dist[STRENGTH] = 3;
                case ACCURATE_MODE -> dist[ATTACK] = 3;
                case DEFENSIVE_MODE -> dist[DEFENSE] = 3;
                default -> {}
            }
            dist[HITS] = 1;
            experience.award(pk, dist, exp, true);
        }
        killer.killType = 0;
        deaths.killed(killed, killer);
        if (killer instanceof Player pk) {
            fastrsc.server.player.Parties.update(world, pk);
        }
    }

    private static boolean prayer(Player p, int id) {
        return id < p.prayers.length && p.prayers[id];
    }

    /** {@code CombatEvent.sendSound} (CombatEvent.java:288-301): armoured NPCs and players clank, the undead rattle. */
    private static String combatSound(Mob other, boolean damaged) {
        if (other instanceof Npc n) {
            if (contains(ARMOR_NPCS, n.id)) {
                return damaged ? "combat2b" : "combat2a";
            }
            if (contains(UNDEAD_NPCS, n.id)) {
                return damaged ? "combat3b" : "combat3a";
            }
            return damaged ? "combat1b" : "combat1a";
        }
        return damaged ? "combat2b" : "combat2a";
    }

    private static boolean contains(int[] a, int v) {
        for (int x : a) {
            if (x == v) {
                return true;
            }
        }
        return false;
    }

    /** {@code Constants.ARMOR_NPCS} and {@code UNDEAD_NPCS} (Constants.java:65-69), the first's typo included. */
    private static final int[] ARMOR_NPCS = {66, 102, 189, 277, 322, 401324, 323, 632, 633};
    private static final int[] UNDEAD_NPCS = {15, 53, 80, 178, 664, 41, 52, 68, 180, 214, 319, 40, 45, 46, 50, 179, 195, 516, 542};

    /**
     * The reference's hit-debug line (reference CombatEvent.java:308-360): in an embedded server, to
     * each player in the round whose cache holds {@code hit_debug}, the formula's inputs as read.
     */
    private void hitDebug(Mob hitter, Mob target, int damage, int round) {
        emitHitDebug(hitter, target, damage, true, round);
        emitHitDebug(target, hitter, damage, false, round);
    }

    /**
     * The reference's cast-debug line (reference SpellHandler.java:1815-1845): in an embedded server, to a caster
     * whose cache holds {@code hit_debug}, a damage spell's tick, name, weapon and damage as it takes its runes.
     */
    public void castDebug(Player p, String spell, int damage, Mob target) {
        if (!testCapability || !p.cache.containsKey("hit_debug")) {
            return;
        }
        message(p, "castdebug {\"tick\":" + world.tick() + ",\"spell\":\"" + spell + "\",\"weapon\":" + gear.weapon(p)
                + ",\"dmg\":" + damage + ",\"opp\":\"" + (target instanceof Npc n ? String.valueOf(n.id) : "p") + "\"}");
    }

    private void emitHitDebug(Mob subject, Mob other, int damage, boolean subjectIsHitter, int round) {
        if (!(subject instanceof Player p) || !testCapability || !p.cache.containsKey("hit_debug")) {
            return;
        }
        int weapon = gear.weapon(p);
        StringBuilder prayers = new StringBuilder();
        for (int id = 0; id < 14; id++) {
            if (prayer(p, id)) {
                if (prayers.length() > 0) {
                    prayers.append(',');
                }
                prayers.append(id);
            }
        }
        boolean negated = !subjectIsHitter && other.isNpc() && prayer(p, PARALYZE_MONSTER);
        String opp = other instanceof Npc n ? String.valueOf(n.id) : "p:" + ((Player) other).username;
        int[] pts = gear.points(p);
        message(p, "hitdebug {\"role\":\"" + (subjectIsHitter ? "attacker" : "defender") + "\",\"tick\":" + world.tick()
                + ",\"round\":" + round + ",\"dmg\":" + damage + ",\"style\":" + p.combatStyle + ",\"weapon\":" + weapon
                + ",\"aim\":" + pts[0] + ",\"power\":" + pts[1] + ",\"prayers\":[" + prayers + "],\"negated\":" + negated
                + ",\"opp\":\"" + opp + "\"}");
    }

    /** A Rowdy Guard's line alone, {@code Rowdy.executeScript}'s message without its yell (Rowdy.java:21-22; U231). */
    public void rowdySpotted(Player p) {
        CombatScripts.rowdySpotted(p);
    }

    /** The aggro scripts {@code new AggroEvent} runs in its constructor (AggroEvent.java:13-19). */
    public void aggroScripts(Npc n, Mob victim) {
        CombatScripts.onAggro(this, n, victim);
    }

    public boolean gearEquipped(Player p, int id) {
        return gear.equipped(p, id);
    }
}
