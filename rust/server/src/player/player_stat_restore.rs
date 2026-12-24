//! A player's stat restoration.

use crate::event::{Body, Dedup, EventId, GameEvent};
use crate::fault::Fault;
use crate::login::skill_table::HITS;
use crate::login::world_entry;
use crate::model::{GameWorld, MobRef, PlayerId};
use crate::protocol::outbound::{Outbound, ServerMessage, Stat};
use fastrsc_java::string as jstr;

/// `Skill.PRAYER`.
const PRAYER: usize = 5;
/// `Prayers.RAPID_RESTORE` and `RAPID_HEAL` (Prayers.java:7).
const RAPID_RESTORE: usize = 6;
const RAPID_HEAL: usize = 7;

/// A player's `StatRestorationEvent` (reference event/rsc/impl/StatRestorationEvent.java), every tick: a stat away
/// from its maximum moves one level towards it once 100 ticks have passed since the last restoration, hits on a
/// cycle of its own that comes round every 101 ticks from the login; a stat back to normal says so. Rapid restore
/// halves the stats' cycle and rapid heal the hits' (StatRestorationEvent.java:59-99). The player holds it
/// ([`crate::model::Player::stat_restore`]); its event runs it.
pub struct PlayerStatRestore {
    /// `restoringStats`, a `HashMap<Integer, Integer>`, by skill: whether each is in it, its value, and when it
    /// went in. The map iterates by bucket (`key & (capacity - 1)`), then by insertion within a bucket; the table
    /// grows from 16 to 32 buckets past twelve entries and never shrinks.
    restoring: Vec<bool>,
    value: Vec<i32>,
    since: Vec<i64>,
    size: i32,
    capacity: i32,
    sequence: i64,
    restoring_hits: bool,
    last_stat_restoration: i64,
    last_hit_restoration: i64,
}

/// The event's body: the restoration of the player it names.
struct Run(PlayerId);

impl PlayerStatRestore {
    fn new(skills: usize, now: i64) -> PlayerStatRestore {
        PlayerStatRestore {
            restoring: vec![false; skills],
            value: vec![0; skills],
            since: vec![0; skills],
            size: 0,
            capacity: 16,
            sequence: 0,
            restoring_hits: false,
            last_stat_restoration: now,
            last_hit_restoration: now,
        }
    }

    /// The player's restoration and its event, each tick of the player's own; the event is the caller's to add.
    pub fn start(world: &mut GameWorld, p: PlayerId) -> GameEvent {
        let state = PlayerStatRestore::new(world.skills.count(), world.game_time());
        let player = world.player_mut(p);
        player.stat_restore = Some(state);
        GameEvent::new(Some(MobRef::Player(p)), "StatRestorationEvent", Dedup::AllowMultiple, 1, Box::new(Run(p)))
            .of_player(player.username_hash)
    }

    fn put(&mut self, skill: usize, v: i32) {
        self.value[skill] = v;
        if self.restoring[skill] {
            return;
        }
        self.restoring[skill] = true;
        self.since[skill] = self.sequence;
        self.sequence += 1;
        self.size += 1;
        if self.size > self.capacity * 3 / 4 {
            self.capacity *= 2;
        }
    }

    fn remove(&mut self, skill: usize) {
        self.restoring[skill] = false;
        self.size -= 1;
    }

    /// Whether skill `a` comes before `b` in the map's order: by bucket, then by when it went in.
    fn before(&self, a: usize, b: usize, mask: usize) -> bool {
        let ba = a & mask;
        let bb = b & mask;
        ba < bb || ba == bb && self.since[a] < self.since[b]
    }

    /// `tryResyncStat`: the stat cycle starts over while nothing is restoring (StatRestorationEvent.java:179-183).
    pub fn try_resync_stat(&mut self, now: i64) {
        if self.size == 0 {
            self.last_stat_restoration = now;
        }
    }

    fn run(&mut self, world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
        let lacks_prayers = world.config.retro.lacks_prayers;
        let skills = world.skills.count();
        let player = world.player(p);
        for skill in 0..skills {
            if skill == PRAYER && !lacks_prayers {
                continue;
            }
            let away = player.level[skill] != player.max_level[skill];
            if skill == HITS {
                if !self.restoring_hits && away {
                    self.restoring_hits = true;
                }
            } else if away && !self.restoring[skill] {
                self.put(skill, 1);
            }
        }
        let now = world.game_time();
        let game_tick = i64::from(world.game_tick);
        let mut restored_hits = false;
        let mut restored_stats = false;
        let hits_delay = (if player.prayers[RAPID_HEAL] { 50 } else { 100 }) * game_tick;
        // The hits cycle comes round whether or not hits are restoring, so it keeps the phase it had from the login, a
        // deliberate deviation (design §2, U201).
        let hits_cycle = now - self.last_hit_restoration > hits_delay;
        if self.restoring_hits && hits_cycle {
            self.normalize(world, p, HITS)?;
            restored_hits = true;
            // A party member's hits shown to those who see it, and the party list to its members.
            if world.player(p).party.is_some() {
                let player = world.player_mut(p);
                player.hp_update = player.index;
                if world.config.party.want_parties {
                    super::parties::update(world, p)?;
                }
            }
        }
        let delay = (if world.player(p).prayers[RAPID_RESTORE] { 50 } else { 100 }) * game_tick;
        // The test stands for the whole pass: nothing in it moves the time or the last restoration.
        if self.size > 0 && now - self.last_stat_restoration > delay {
            let mask = self.capacity as usize - 1;
            let mut order: Vec<usize> = Vec::new();
            for skill in 0..self.restoring.len() {
                if !self.restoring[skill] {
                    continue;
                }
                let mut at = order.len();
                order.push(skill);
                while at > 0 && self.before(skill, order[at - 1], mask) {
                    order[at] = order[at - 1];
                    at -= 1;
                }
                order[at] = skill;
            }
            for skill in order {
                self.normalize(world, p, skill)?;
                restored_stats = true;
                if self.value[skill] == 0 {
                    self.remove(skill);
                    let name = jstr::to_lower_case(world.skills.short_names[skill]);
                    let message = format!("Your {name} ability has returned to normal.");
                    world.player_mut(p).send(&Outbound::ServerMessage(ServerMessage {
                        icon: 0,
                        r#type: 0,
                        message,
                    }))?;
                }
            }
        }
        if hits_cycle {
            self.last_hit_restoration = now;
        }
        if restored_stats {
            self.last_stat_restoration = now;
        }
        // A client without single stat updates is sent every stat once for a pass that restored any
        // (StatRestorationEvent.java:119-121).
        if !world.player(p).profile.skill_update_packet && (restored_hits || restored_stats) {
            let all = world_entry::stats(&world.config, world.player(p))?;
            world.player_mut(p).send(&Outbound::Stats(all))?;
        }
        Ok(())
    }

    /// `normalizeLevel`: one level towards the maximum, sent to a client that takes a single stat update
    /// (StatRestorationEvent.java:56, ClientLimitations.java:181-183). Upstream's prayer points follow prayer
    /// (:130-151), which only a world without prayers restores, where nothing drains them.
    fn normalize(&mut self, world: &mut GameWorld, p: PlayerId, skill: usize) -> Result<(), Fault> {
        let player = world.player_mut(p);
        let mut cur = player.level[skill];
        let norm = player.max_level[skill];
        if cur != norm {
            cur += if cur > norm { -1 } else { 1 };
            player.level[skill] = cur.max(0);
            if player.profile.skill_update_packet {
                let stat = Stat {
                    skill: skill as i32,
                    current: player.level[skill],
                    max: player.max_level[skill],
                    xp: player.xp[skill],
                };
                player.send(&Outbound::Stat(stat))?;
            }
        }
        if cur == norm {
            if skill == HITS {
                self.restoring_hits = false;
            } else {
                self.put(skill, 0);
            }
        }
        Ok(())
    }
}

impl Body for Run {
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        let p = self.0;
        if world.player(p).mob.removed {
            world.stop_event(id);
            return Ok(());
        }
        let mut state = world.player_mut(p).stat_restore.take().expect("the player's restoration, set as it started");
        let result = state.run(world, p);
        world.player_mut(p).stat_restore = Some(state);
        result
    }
}
