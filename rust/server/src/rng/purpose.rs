//! The purposes of the streams fastrsc draws so far, as the registry names them (rng-streams §6). A stream's name is
//! part of its key, so these must match the reference's byte for byte.

/// World: 1,999 `nextInt(i)` per shuffle (`PidShuffler.java:20-22`).
pub const PID_SHUFFLE: &str = "pid-shuffle";
/// World: one `nextInt(Integer.MAX_VALUE)` per plugin instance, at boot.
pub const PLUGIN_ORDER: &str = "plugin-order";
/// Connection (accept ordinal): draw 0, `nextInt(Integer.MAX_VALUE)` (`RSCSessionIdSender.java:28`).
pub const SESSION_ID: &str = "session-id";
/// NPC: the roam target (`Npc.java:1126-1127`), with no coin before it (U193).
pub const NPC_ROAM: &str = "npc-roam";
/// NPC: one `nextInt(8 * tickFactor)` each tick the roam is due, idle or on an idle walk, a walk on 0 (U193).
pub const NPC_ROAM_START: &str = "npc-roam-start";
/// World: a shuffle per login executor queue per lockstep pass, none for fewer than two requests.
pub const LOGIN_ORDER: &str = "login-order";
/// Player: four `nextInt()` per bcrypt salt, `Random.nextBytes` of 16 (reference DataConversions.java:143-146).
pub const BCRYPT_SALT: &str = "bcrypt-salt";
/// World: the holiday drop's spots and items, a walk whose length depends on its own draws
/// (`HolidayDropEvent.java:57`, `:66`, `:69`).
pub const HOLIDAY_DROP: &str = "holiday-drop";
/// The pair: who strikes first in a duel between equal combat levels (`PlayerDuelHandler.java:290`), owned by
/// [`duel_pair`].
pub const DUEL_FIRST: &str = "duel-first";

/// The owner of a pair's stream (rng-streams §3): `lo * 0x9e3779b97f4a7c15 + hi` of the two `usernameHash`es, `lo`
/// the smaller, wrapping.
pub fn duel_pair(a: i64, b: i64) -> i64 {
    let lo = a.min(b);
    let hi = a.max(b);
    lo.wrapping_mul(0x9e3779b97f4a7c15_u64 as i64).wrapping_add(hi)
}
/// An NPC's retreat, keyed by its index: the tile of its box it walks to.
pub const NPC_RETREAT: &str = "npc-retreat";

/// A combat stream's two names: a player's under the bare purpose, keyed by its `usernameHash`; an NPC's under
/// `purpose@npc`, keyed by its index (rng-streams §3).
pub struct Combat {
    pub player: &'static str,
    pub npc: &'static str,
}

/// The attacker: the accuracy roll, two draws for its `Math.random()` (CombatFormula.java:109-123).
pub const MELEE_ACCURACY: Combat = Combat { player: "melee-accuracy", npc: "melee-accuracy@npc" };
/// The attacker: the damage roll, drawn on a miss too and not at all for a max roll of 0 or less
/// (CombatFormula.java:32-36).
pub const MELEE_DAMAGE: Combat = Combat { player: "melee-damage", npc: "melee-damage@npc" };
pub const RANGED_ACCURACY: Combat = Combat { player: "ranged-accuracy", npc: "ranged-accuracy@npc" };
/// The attacker: on a hit only (CombatFormula.java:202-215).
pub const RANGED_DAMAGE: Combat = Combat { player: "ranged-damage", npc: "ranged-damage@npc" };
/// The hitter: `1 + nextInt(50)` a round a poisoned weapon may poison in (CombatEvent.java:170).
pub const POISON_PROC: Combat = Combat { player: "poison-proc", npc: "poison-proc@npc" };
/// The hitter, a player at a player: `1 + nextInt(4)` (PlayerPoisonScript.java:25-26).
pub const PLAYER_POISON_SCRIPT: Combat =
    Combat { player: "combat-script:PlayerPoisonScript", npc: "combat-script:PlayerPoisonScript@npc" };
/// The hitter, a poisonous NPC at a player: `nextInt(100)` (NpcPoisonPlayerScript.java:20-27).
pub const NPC_POISON_PLAYER_SCRIPT: Combat =
    Combat { player: "combat-script:NpcPoisonPlayerScript", npc: "combat-script:NpcPoisonPlayerScript@npc" };
/// The fight's attacker: the breath's draws (DragonFireBreath.java:76-93).
pub const DRAGON_FIRE_BREATH: Combat =
    Combat { player: "combat-script:DragonFireBreath", npc: "combat-script:DragonFireBreath@npc" };
/// The shooter: `nextInt(7)`, the arrow lost on all but 0 (Formulae.java:651-653).
pub const AMMO_DROP: Combat = Combat { player: "ammo-drop", npc: "ammo-drop@npc" };
/// The wearer: one U[1,99] roll a cape (SkillCapes.java:249-251).
pub const CAPE_DEFENSE: &str = "cape-defense";
pub const CAPE_ATTACK: &str = "cape-attack";
pub const CAPE_STRENGTH: &str = "cape-strength";
/// The NPC, by its index: the drop pass's rolls (DropTable.java:139-210).
pub const NPC_DROP: &str = "npc-drop";
/// The wearer: one U[1,99] roll a crown (EnchantedCrowns.java:23-48).
pub const CROWN_OCCULT: &str = "crown-occult";
pub const CROWN_HERBALIST: &str = "crown-herbalist";
pub const CROWN_MIMICRY: &str = "crown-mimicry";
pub const CROWN_ARTISAN: &str = "crown-artisan";

/// A gnome baller's tackle (NpcBehavior.java:299-326), owned by the gnome.
pub const GNOME_TACKLE: &str = "gnome-tackle";
