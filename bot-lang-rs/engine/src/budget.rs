//! The bots' buckets (the lab's CPU strip draws them, web/frontend/src/lab/bots/game/cpu.ts), as a shard of bots spends them. A bot's bucket is
//! its character's: a new one is full, a tick the bot runs earns it `earn`, it holds `carry` at most, and while the bot
//! does not run it neither earns nor spends, kept as it was; hosted, it is stored with the character. A bot's tick
//! takes `limit` at most, its script's work and its navigators' plans together: what its bucket holds, `tick` at most.
//! So a bucket never owes, and a world's tick takes `tick` a bot at most. With nothing in its bucket a bot skips its
//! tick. `pooled`, the bots share one bucket: it earns `earn` for each bot whose tick begins and holds `carry` for each
//! of the bots whose ticks began in the last tick or in this one, whichever are more. The bots are served as given,
//! from one further each tick. Bots are indexes.

pub struct Buckets {
    /// What a bot earns a tick it runs (api.rs `EARN`).
    pub earn: u64,
    pub carry: u64,
    /// The most a bot's tick takes (cpu.ts `TICK_LIMIT`): eight ticks' earnings.
    pub tick: u64,
    pub pooled: bool,
    /// What each bot's bucket holds; pooled, the first is the bots'.
    kept: Vec<u64>,
    /// Per bot, whether its tick began in the last tick, and in the one under way.
    last: Vec<bool>,
    begun: Vec<bool>,
    /// The ticks over.
    turns: usize,
}

impl Buckets {
    pub fn new(earn: u64, carry: u64, bots: usize, pooled: bool) -> Buckets {
        assert!(earn > 0 && carry >= earn, "buckets of {earn} {carry}");
        Buckets {
            earn,
            carry,
            tick: 8 * earn,
            pooled,
            kept: if pooled { vec![0] } else { vec![carry; bots] },
            last: vec![false; bots],
            begun: vec![false; bots],
            turns: 0,
        }
    }

    #[inline]
    fn pool(&self) -> u64 {
        let last = self.last.iter().filter(|&&b| b).count();
        let now = self.begun.iter().filter(|&&b| b).count();
        last.max(now) as u64 * self.carry
    }

    /// `bots`' ticks begin, in the tick under way: each that has not begun in it earns its bucket `earn`, up to its
    /// cap. The order to serve them in: as given, from one further each tick.
    pub fn enter(&mut self, bots: &[usize]) -> Vec<usize> {
        let mut began = 0;
        for &b in bots {
            if !self.begun[b] {
                self.begun[b] = true;
                began += 1;
                if !self.pooled {
                    self.kept[b] = (self.kept[b] + self.earn).min(self.carry);
                }
            }
        }
        if self.pooled {
            self.kept[0] = (self.kept[0] + began * self.earn).min(self.pool());
        }
        let first = if bots.is_empty() { 0 } else { self.turns % bots.len() };
        bots[first..].iter().chain(&bots[..first]).copied().collect()
    }

    /// The tick is over. Pooled, the bucket holds `carry` for each bot whose tick began in it, and loses the rest.
    pub fn turn(&mut self) {
        std::mem::swap(&mut self.last, &mut self.begun);
        self.begun.fill(false);
        if self.pooled {
            self.kept[0] = self.kept[0].min(self.pool());
        }
        self.turns += 1;
    }

    /// What bot `b`'s bucket holds at most.
    #[cfg(test)]
    pub fn cap(&self, b: usize) -> u64 {
        if self.pooled {
            self.pool()
        } else {
            let _ = b;
            self.carry
        }
    }

    /// What bot `b`'s bucket holds.
    #[inline]
    pub fn saved(&self, b: usize) -> u64 {
        self.kept[if self.pooled { 0 } else { b }]
    }

    /// What bot `b`'s tick may take from here: what its bucket holds, `tick` at most.
    #[inline]
    pub fn limit(&self, b: usize) -> u64 {
        self.saved(b).min(self.tick)
    }

    /// Bot `b`'s tick took `work`: its bucket never owes.
    #[inline]
    pub fn spend(&mut self, b: usize, work: u64) {
        assert!(self.begun[b], "a bot whose tick has not begun");
        let i = if self.pooled { 0 } else { b };
        self.kept[i] = self.kept[i].saturating_sub(work);
    }
}

#[cfg(test)]
mod tests {
    use super::Buckets;

    use bot_lang::api::{BUCKET, EARN, ROUTE_PLAN};

    const E: u64 = EARN as u64;
    const C: u64 = BUCKET as u64;

    /// A tick of `bots`, each served spending `work` of what its limit lets it: those that ran.
    fn tick(sh: &mut Buckets, bots: &[usize], work: u64) -> Vec<usize> {
        let mut ran = Vec::new();
        for b in sh.enter(bots) {
            let limit = sh.limit(b);
            if limit > 0 {
                sh.spend(b, work.min(limit));
                ran.push(b);
            }
        }
        sh.turn();
        ran
    }

    /// budget.ts's rules, by its quota.test.ts: a new bot's bucket full, `EARN` a tick it runs, kept while it does
    /// not, a tick's limit what it holds and eight ticks' earnings at most.
    #[test]
    fn a_bots_bucket_is_its_own_full_when_new_and_kept_while_it_does_not_run() {
        let mut sh = Buckets::new(E, C, 3, false);
        assert_eq!((sh.saved(0), sh.cap(0), sh.limit(0)), (C, C, 8 * E));
        // Spending all it may each tick: the bucket once, then a tick's earnings a tick.
        let mut spent = 0;
        for t in 0..100 {
            sh.enter(&[0]);
            let limit = sh.limit(0);
            assert_eq!(limit, if t == 0 { C } else { E });
            sh.spend(0, limit);
            spent += limit;
            sh.turn();
        }
        assert_eq!(spent, C + 99 * E);
        assert_eq!((sh.saved(0), sh.saved(1)), (0, C), "another's is its own");
        // Not running, it neither earns nor spends; running again gains its tick's earnings and no more.
        tick(&mut sh, &[0], 0);
        tick(&mut sh, &[0], 0);
        for _ in 0..100 {
            tick(&mut sh, &[1], 0);
        }
        assert_eq!(sh.saved(0), 2 * E);
        sh.enter(&[0]);
        sh.enter(&[0]);
        assert_eq!(sh.saved(0), 3 * E);
        // More than it holds is all it holds: never owing.
        sh.spend(0, 5 * E);
        assert_eq!((sh.saved(0), sh.limit(0)), (0, 0));
        sh.turn();
        // A new route's price waits for four ticks' earnings.
        let mut waited = 0;
        loop {
            sh.enter(&[0]);
            if sh.limit(0) >= ROUTE_PLAN as u64 {
                break;
            }
            sh.turn();
            waited += 1;
        }
        assert_eq!(waited, 3);
    }

    #[test]
    fn pooled_the_bucket_earns_a_ticks_earnings_a_bot_and_holds_eight_a_bot() {
        let (s, c) = (E, C);
        let mut sh = Buckets::new(E, C, 3, true);
        for t in 1..=12 {
            sh.enter(&[0]);
            assert_eq!((sh.saved(0), sh.cap(0)), (t.min(8) * s, c));
            sh.turn();
        }
        // A second bot starts: its earnings with the first's, the cap sixteen ticks'.
        sh.enter(&[0, 1]);
        assert_eq!((sh.saved(1), sh.cap(1)), (c + 2 * s, 2 * c));
        sh.turn();
        for _ in 0..10 {
            tick(&mut sh, &[0, 1], 0);
        }
        sh.enter(&[0, 1, 2]);
        assert_eq!((sh.saved(0), sh.cap(0), sh.limit(0)), (2 * c + 3 * s, 3 * c, 8 * s));
        sh.turn();
        // Two stop: what the bucket held past the one left's cap is lost. None: nothing held.
        tick(&mut sh, &[2], 0);
        assert_eq!((sh.saved(0), sh.cap(0)), (c, c));
        tick(&mut sh, &[], 0);
        assert_eq!((sh.saved(0), sh.cap(0)), (0, 0));
        // Started again, a tick's earnings; another put in a bot's place within the tick adds nothing.
        sh.enter(&[2]);
        assert_eq!(sh.saved(0), s);
        sh.turn();
        for _ in 0..8 {
            tick(&mut sh, &[2], 0);
        }
        sh.enter(&[1]);
        assert_eq!((sh.saved(0), sh.cap(0)), (c, c));
        sh.spend(1, 2 * c);
        assert_eq!(sh.saved(0), 0, "never owing");
    }

    #[test]
    fn the_bots_are_served_from_one_further_each_tick() {
        let bots = [0, 1, 2];
        let mut sh = Buckets::new(E, C, 3, true);
        let mut orders = Vec::new();
        for _ in 0..4 {
            orders.push(sh.enter(&bots));
            sh.turn();
        }
        assert_eq!(orders, [[0, 1, 2], [1, 2, 0], [2, 0, 1], [0, 1, 2]]);
        // Pooled, each wants three ticks' earnings a tick, and the three earn three: one runs a tick, each in turn.
        let mut sh = Buckets::new(E, C, 3, true);
        let mut ran = [0u32; 3];
        for _ in 0..3000 {
            for b in tick(&mut sh, &bots, 3 * E) {
                ran[b] += 1;
            }
        }
        assert_eq!(ran.iter().sum::<u32>(), 3000);
        assert!(ran.iter().max().unwrap() - ran.iter().min().unwrap() <= 1, "{ran:?}");
    }

    /// A new route's price, the walk to a near tile that needs none, and the steps a `nearest*` answers within, as
    /// the runtime's table has them (api.rs `ROUTE_PLAN`, `NEAR_WALK`, `NEAREST_STEPS`), are the walker's.
    #[cfg(feature = "native-walker")]
    #[test]
    fn the_route_rules_the_table_tells_are_the_walkers() {
        use bot_lang::api::{NEAREST_WORK_DEN, NEAREST_WORK_NUM};
        assert_eq!(ROUTE_PLAN as u64, walk::step::PLAN_PRICE * NEAREST_WORK_NUM as u64 / NEAREST_WORK_DEN as u64);
        assert_eq!(bot_lang::api::NEAR_WALK, walk::step::ROUTE_REACH);
        assert_eq!(bot_lang::api::NEAREST_STEPS, walk::local::NEAREST_RADIUS);
    }

    /// `nearestScenery`'s and `nearestWall`'s search's terms, as the docs tell them (api.rs `NEAREST_SITE_TARGET`, …),
    /// are the walker's.
    #[cfg(feature = "native-walker")]
    #[test]
    fn the_scenery_search_the_docs_tell_is_the_walkers() {
        use bot_lang::api::{NEAREST_SITE_LOOKUP, NEAREST_SITE_TARGET, NEAREST_WALK_TILE};
        assert_eq!(NEAREST_SITE_TARGET as u64, walk::step::TARGET_UNITS + walk::step::SITE_TARGET_UNITS);
        assert_eq!(NEAREST_SITE_LOOKUP as u64, walk::step::SITE_LOOKUP_UNITS);
        assert_eq!(NEAREST_WALK_TILE as u64, walk::near::WALK_TILE_UNITS);
    }
}
