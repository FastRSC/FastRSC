//! A plugin's run of repetitions and its progress bar (`fastrsc.server.player.Batch`): upstream's `Batch`
//! (plugins/Batch.java), which content's `startbatch` makes, sets on the player and its script, and moves with
//! `updatebatch`. The bar shows only with `batch_progression` and more than one repetition.

use crate::action::actions;
use crate::event::{Body, Dedup, EventId, GameEvent};
use crate::fault::Fault;
use crate::model::npc::Interaction;
use crate::model::{GameWorld, PlayerId};
use crate::protocol::outbound::ProgressBar;
use std::cell::RefCell;
use std::rc::Rc;

/// A batch, the player's and its script's.
pub type BatchRef = Rc<RefCell<Batch>>;

#[derive(Debug)]
pub struct Batch {
    player: PlayerId,
    current: i32,
    total_batch: i32,
    delay: i32,
    showing_bar: bool,
    completed: bool,
    location_x: i32,
    location_y: i32,
}

struct CloseBar {
    player: PlayerId,
}

impl Body for CloseBar {
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        let sent = actions::send(world, self.player, ProgressBar { interface_id: 2, delay: 0, times_repeat: 0 });
        world.release_player(self.player);
        world.stop_event(id);
        sent
    }
}

fn want_batching(world: &GameWorld) -> bool {
    world.config.custom.batch_progression
}

impl Batch {
    pub fn new(world: &GameWorld, player: PlayerId) -> BatchRef {
        let mob = &world.player(player).mob;
        Rc::new(RefCell::new(Batch {
            player,
            current: 0,
            total_batch: 0,
            delay: 0,
            showing_bar: false,
            completed: false,
            location_x: mob.x,
            location_y: mob.y,
        }))
    }

    /// `initialize` (Batch.java:32-37): the bar's delay three ticks of milliseconds.
    pub fn initialize(&mut self, world: &GameWorld, total_batch: i32) {
        self.current = 0;
        self.delay = world.game_tick.wrapping_mul(3);
        self.total_batch = total_batch;
        self.completed = false;
    }

    /// `start` (Batch.java:42-47).
    pub fn start(&mut self, world: &mut GameWorld) -> Result<(), Fault> {
        if want_batching(world) && self.total_batch > 1 {
            let bar = ProgressBar { interface_id: 1, delay: self.delay, times_repeat: self.total_batch };
            actions::send(world, self.player, bar)?;
            self.showing_bar = true;
        }
        Ok(())
    }

    /// `stop` (Batch.java:53-66): the bar closes three ticks on, by a server event ("Close Batch Bar", a
    /// `SingleEvent` of no owner).
    pub fn stop(&mut self, world: &mut GameWorld) {
        if want_batching(world) && self.showing_bar {
            // DelayedEvent's milliseconds as ticks rounded up (DelayedEvent.java:15-17).
            let ticks = (f64::from(self.delay) / f64::from(world.game_tick)).ceil() as i64;
            // The event names the player past its logout: it holds the player's object until it runs.
            world.hold_player(self.player);
            let body = Box::new(CloseBar { player: self.player });
            world.add_event(GameEvent::new(None, "Close Batch Bar", Dedup::AllowMultiple, ticks, body));
            self.showing_bar = false;
        }
        self.completed = true;
    }

    /// `update` (Batch.java:72-92): a player off the batch's tile stops it, but on the first count of an NPC
    /// operation (thieving), which may begin a tile off and moves the tile to the player's; otherwise one more, the
    /// bar moved, and the batch stopped at its total.
    pub fn update(&mut self, world: &mut GameWorld) -> Result<(), Fault> {
        let player = world.player(self.player);
        let (x, y) = (player.mob.x, player.mob.y);
        let x_diff = self.location_x.wrapping_sub(x).wrapping_abs();
        let y_diff = self.location_y.wrapping_sub(y).wrapping_abs();
        if player.npc_interaction == Some(Interaction::NpcOp) && self.current == 0 && x_diff <= 1 && y_diff <= 1 {
            self.location_x = x;
            self.location_y = y;
        }
        if x != self.location_x || y != self.location_y {
            self.stop(world);
            return Ok(());
        }
        self.current = self.current.wrapping_add(1);
        if want_batching(world) && self.showing_bar {
            actions::send(world, self.player, ProgressBar { interface_id: 3, delay: 0, times_repeat: self.current })?;
        }
        if self.current == self.total_batch {
            self.stop(world);
        }
        Ok(())
    }

    /// `setLocation`, content's `updatebatchlocation`.
    pub fn set_location(&mut self, x: i32, y: i32) {
        self.location_x = x;
        self.location_y = y;
    }

    pub fn player(&self) -> PlayerId {
        self.player
    }

    pub fn is_first_in_batch(&self) -> bool {
        self.current == 0
    }

    pub fn is_showing_bar(&self) -> bool {
        self.showing_bar
    }

    pub fn is_complete(&self) -> bool {
        self.completed
    }
}
