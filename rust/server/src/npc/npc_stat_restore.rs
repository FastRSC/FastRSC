//! Each NPC's stat restoration.

use crate::model::npc::{HITS, RESTORED_SKILLS};
use crate::model::{GameWorld, Npc};

/// Each NPC's `StatRestorationEvent`, one per NPC in index order, every tick (StatRestorationEvent.java:30-135): a
/// stat away from its maximum moves one level towards it every 100 ticks; hits only on the NPC's own heal cycle,
/// synced at (re)spawn, of [`hits_period`] ticks. With every stat full it does nothing.
pub struct NpcStatRestore {
    last_stat: Vec<i64>,
    last_hit: Vec<i64>,
    restoring_hits: Vec<bool>,
    /// Per NPC and skill: restoring (1), finished (0, kept until the restore pass removes it), or absent (-1).
    restoring: Vec<Option<[i8; 4]>>,
}

impl NpcStatRestore {
    /// `slots`: the world's NPC list capacity; `now`: its game time.
    pub fn new(slots: usize, now: i64) -> NpcStatRestore {
        NpcStatRestore {
            last_stat: vec![now; slots],
            last_hit: vec![now; slots],
            restoring_hits: vec![false; slots],
            restoring: vec![None; slots],
        }
    }

    /// A new NPC's `StatRestorationEvent`: both cycles from now, nothing restoring.
    pub fn spawned(&mut self, index: usize, now: i64) {
        self.last_stat[index] = now;
        self.last_hit[index] = now;
        self.restoring_hits[index] = false;
        self.restoring[index] = None;
    }

    /// `tryResyncHit` (StatRestorationEvent.java:185-192): with its hits full, the heal cycle starts over now.
    pub fn respawned(&mut self, n: &Npc, now: i64) {
        if n.level[HITS] == n.max_level[HITS] {
            self.last_hit[n.index as usize] = now;
            self.restoring_hits[n.index as usize] = false;
        }
    }

    /// `tryResyncStat` (StatRestorationEvent.java:179-183): with no stat restoring, the stat cycle starts over now.
    pub fn resync_stat(&mut self, n: &Npc, now: i64) {
        if self.restoring[n.index as usize].is_none_or(|r| r.iter().all(|&s| s < 0)) {
            self.last_stat[n.index as usize] = now;
        }
    }

    /// Whether the NPC's pass would change nothing: every stat at its maximum, and none restoring or kept as
    /// finished.
    pub fn idle(&self, n: &Npc) -> bool {
        let i = n.index as usize;
        if self.restoring_hits[i] {
            return false;
        }
        if self.restoring[i].is_some_and(|r| r.iter().any(|&s| s >= 0)) {
            return false;
        }
        (0..RESTORED_SKILLS).all(|skill| n.level[skill] == n.max_level[skill])
    }

    /// The NPC's pass at game time `now`, a stat's restoration `delay` ms apart.
    fn run(&mut self, n: &mut Npc, now: i64, delay: i64, game_tick: i64) {
        let i = n.index as usize;
        for skill in 0..RESTORED_SKILLS {
            let away = n.level[skill] != n.max_level[skill];
            if skill == HITS {
                if !self.restoring_hits[i] && away {
                    self.restoring_hits[i] = true;
                }
            } else if away {
                let r = self.restoring[i].get_or_insert([-1; 4]);
                if r[skill] < 0 {
                    r[skill] = 1;
                }
            }
        }
        if self.restoring_hits[i] {
            let hits_delay = hits_period(n.id) * game_tick;
            let delta_cycles = (now - self.last_hit[i]) / hits_delay;
            // An NPC's hits come back on its own cycle, a tick into it (StatRestorationEvent.java:79-83).
            if (now - (self.last_hit[i] + delta_cycles * hits_delay)) / game_tick == 1 {
                self.normalize(n, HITS);
            }
        }
        let mut restored_stats = false;
        if self.restoring[i].is_some() {
            for skill in 0..RESTORED_SKILLS {
                let state = self.restoring[i].expect("checked above")[skill];
                if state < 0 || now - self.last_stat[i] <= delay {
                    continue;
                }
                self.normalize(n, skill);
                restored_stats = true;
                let r = self.restoring[i].as_mut().expect("checked above");
                if r[skill] == 0 {
                    r[skill] = -1;
                }
            }
        }
        if restored_stats {
            self.last_stat[i] = now;
        }
    }

    /// `normalizeLevel`: one level towards the maximum (StatRestorationEvent.java:143-162).
    fn normalize(&mut self, n: &mut Npc, skill: usize) {
        let mut cur = n.level[skill];
        let norm = n.max_level[skill];
        if cur > norm {
            cur -= 1;
        } else if cur < norm {
            cur += 1;
        }
        n.level[skill] = cur;
        if cur == norm {
            if skill == HITS {
                self.restoring_hits[n.index as usize] = false;
            } else {
                self.restoring[n.index as usize].get_or_insert([-1; 4])[skill] = 0;
            }
        }
    }
}

/// The phase: every NPC in index order, the NPCs asleep skipped: each one [`NpcStatRestore::idle`], whose pass would
/// change nothing.
pub fn process(world: &mut GameWorld) {
    let Some(mut restore) = world.stat_restore.take() else { return };
    let now = world.game_time();
    let game_tick = i64::from(world.game_tick);
    let delay = 100 * game_tick;
    for i in 0..world.npc_count {
        if let Some(id) = world.npcs[i]
            && !world.npc_ai.asleep(i, id)
        {
            restore.run(world.npc_mut(id), now, delay, game_tick);
        }
    }
    world.stat_restore = Some(restore);
}

const UNICORN: i32 = 0;
const CHICKEN: i32 = 3;
const LESSER_DEMON: i32 = 22;
const IMP: i32 = 114;
const LESSER_DEMON_WMAZEKEY: i32 = 181;
const GREATER_DEMON: i32 = 184;
const DRAGON: i32 = 196;
const RED_DRAGON: i32 = 201;
const BLUE_DRAGON: i32 = 202;
const BABY_BLUE_DRAGON: i32 = 203;
const GREY_WOLF: i32 = 243;
const WHITE_WOLF: i32 = 248;
const GUARD_DOG: i32 = 262;
const BLACK_DEMON: i32 = 290;
const BLACK_DRAGON: i32 = 291;
const HELLHOUND: i32 = 294;
const BLACK_UNICORN: i32 = 296;
const CHRONOZON: i32 = 315;
const BOUNCER: i32 = 388;
const KING_BLACK_DRAGON: i32 = 477;
const BLACK_DEMON_GRANDTREE: i32 = 568;
const OTHAINIAN: i32 = 645;
const DOOMION: i32 = 646;
const HOLTHION: i32 = 647;
const MERCENARY_CAPTAIN: i32 = 669;
const ROWDY_GUARD: i32 = 716;
const KOLODION_DEMON: i32 = 760;
const NEZIKCHENED: i32 = 769;
const KARAMJA_WOLF: i32 = 775;

/// The ticks between an NPC's hits points, as the recordings show: 20 for the demons, the dragons, the King Black
/// Dragon, Chronozon, Othainian, Doomion, Holthion, Kolodion's demon and Nezikchened, 50 for the unicorns, the imp,
/// the grey, white and Karamja wolves, the hellhound, the guard dog, the bouncer, the rowdy guard and the mercenary
/// captain, and 150 for the chicken,
/// a deliberate deviation (design §2, U194).
/// The other stats keep 100, and so does every type the recordings do not pin.
pub fn hits_period(npc_id: i32) -> i64 {
    match npc_id {
        LESSER_DEMON
        | LESSER_DEMON_WMAZEKEY
        | GREATER_DEMON
        | BLACK_DEMON
        | BLACK_DEMON_GRANDTREE
        | DRAGON
        | RED_DRAGON
        | BLUE_DRAGON
        | BABY_BLUE_DRAGON
        | BLACK_DRAGON
        | KING_BLACK_DRAGON
        | CHRONOZON
        | OTHAINIAN
        | DOOMION
        | HOLTHION
        | KOLODION_DEMON
        | NEZIKCHENED => 20,
        UNICORN | BLACK_UNICORN | IMP | GREY_WOLF | WHITE_WOLF | KARAMJA_WOLF | HELLHOUND | GUARD_DOG | BOUNCER
        | ROWDY_GUARD | MERCENARY_CAPTAIN => 50,
        CHICKEN => 150,
        _ => 100,
    }
}
