//! Sleep (`fastrsc.server.player.Sleep`): the screen and its word (`ActionSender.sendEnterSleep`), the fatigue
//! falling while the player sleeps (`Player.startSleepEvent`), the answer (`SleepHandler`, 45 SLEEPWORD_ENTERED) and
//! waking up (`ActionSender.sendWakeUp`). The sleeping bag and the beds that call into it are content (`Sleeping`).

use super::captcha::Queue;
use super::items;
use super::packets::Cx;
use super::sleep_draws;
use super::sleep_words::SleepWords;
use super::sleepword_settings::SleepwordSettings;
use crate::event::{Body, Dedup, EventId, GameEvent};
use crate::fault::Fault;
use crate::model::player::CacheValue;
use crate::model::player::player::MAX_FATIGUE;
use crate::model::{GameWorld, MobRef, PlayerId};
use crate::protocol::outbound::{Built, ExperienceToggle, Fatigue, Outbound, SleepFatigue, StopSleep};
use fastrsc_java::string;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// `OpcodeOut.SEND_SLEEPSCREEN`, `SEND_SLEEPWORD_INCORRECT` (PayloadCustomGenerator.java:68, :97).
const SLEEPSCREEN: i32 = 117;
const SLEEPWORD_INCORRECT: i32 = 194;

/// The attributes holding the tick the player's last word was sent at, and the event of the word it waits for.
const WORD_SENT: &str = "sleepword_sent_tick";
const WORD_WAITING: &str = "sleepword_waiting";

/// A world's sleep: its words, made as its settings ask, and the queues content's views of its players hold.
pub struct Sleep {
    words: Box<dyn SleepWords>,
    interval_ticks: i64,
    /// `Player.content` as a [`Queue`], for each player whose content holds one.
    queues: RefCell<HashMap<PlayerId, Rc<dyn Queue>>>,
}

impl Sleep {
    /// `words` are the world's sleep words, made as `sleepwords` asks.
    pub fn new(sleepwords: &SleepwordSettings, words: Box<dyn SleepWords>) -> Sleep {
        Sleep { words, interval_ticks: i64::from(sleepwords.interval_ticks), queues: RefCell::new(HashMap::new()) }
    }

    /// The world's sleep words, for content's `CaptchaGenerator`.
    pub fn captcha(&self) -> &dyn SleepWords {
        &*self.words
    }

    /// The player's queue as its content holds it, a word queued or not; none for none.
    pub fn queue(&self, p: PlayerId) -> Option<Rc<dyn Queue>> {
        self.queues.borrow().get(&p).cloned()
    }

    /// The player taken back, and its queue with it.
    pub fn forget(&self, p: PlayerId) {
        self.queues.borrow_mut().remove(&p);
    }

    /// Content's view of the player from now on, none once it has none.
    pub fn set_queue(&self, p: PlayerId, queue: Option<Rc<dyn Queue>>) {
        match queue {
            Some(queue) => self.queues.borrow_mut().insert(p, queue),
            None => self.queues.borrow_mut().remove(&p),
        };
    }
}

fn of(world: &GameWorld) -> Result<Rc<Sleep>, Fault> {
    world.sleep.clone().ok_or_else(|| Fault::not_built("GameServer.boot: the world's sleep words are not built"))
}

fn sent_tick(world: &GameWorld, p: PlayerId) -> Option<i64> {
    world.player(p).mob.attributes.get(&WORD_SENT.to_string()).and_then(|v| v.downcast_ref::<i64>()).copied()
}

/// `ActionSender.sendEnterSleep` (ActionSender.java:422-427): the player is asleep before the word is drawn, so a
/// draw that fails leaves it asleep with no screen.
pub fn enter_sleep(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let sleep = of(world)?;
    let now = world.tick();
    if world.player(p).sleeping
        && let Some(sent) = sent_tick(world, p)
        && now - sent < sleep.interval_ticks
    {
        // A sleeping bag or a bed used again in its sleep: the word it has stands, not a new one each tick
        // (D-sleepword-rate). A client asleep shows only the sleep screen, so only a hostile one sends that.
        return Ok(());
    }
    let player = world.player_mut(p);
    player.sleeping = true;
    player.mob.attributes.put(WORD_SENT.to_string(), Rc::new(now));
    let payload = crate::protocol::outbox::SharedPending::new(sleep.words.generate_later(world, p)?);
    // Kept for a session that attaches while the player sleeps (D-attach).
    let player = world.player_mut(p);
    player.sleep_picture = Some(payload.clone());
    player.send_later(SLEEPSCREEN, Box::new(payload))
}

/// A sleeping player whose client knows nothing of its sleep, a bot channel's reattach (docs/bot-transport.md
/// §3.10): the sleep screen again, with a new word. A deliberate deviation (design §2, D-bot-reattach).
pub fn resend(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    world.player_mut(p).mob.attributes.remove(&WORD_SENT.to_string());
    enter_sleep(world, p)
}

/// `Player.startSleepEvent` (Player.java:2906-2930): the screen's fatigue starts at the player's and falls each
/// tick, by 42,000 in a bed and 8,400 in a sleeping bag or a crude bed, until it is 0 or the player wakes. Only one
/// such event runs per player: while one runs, a second start only resets the screen's fatigue.
pub fn start_sleep_event(world: &mut GameWorld, p: PlayerId, bed: bool) -> Result<(), Fault> {
    let player = world.player_mut(p);
    player.sleep_state_fatigue = player.fatigue;
    let (fatigue, hash) = (player.sleep_state_fatigue, player.username_hash);
    send_sleep_fatigue(world, p, fatigue)?;
    // A DelayedEvent of one game tick (DelayedEvent.java:15-17), ONE_PER_MOB.
    let event = GameEvent::new(
        Some(MobRef::Player(p)),
        "Start Sleep Event",
        Dedup::OnePerMob,
        1,
        Box::new(SleepEvent { player: p, bed }),
    )
    .of_player(hash);
    let id = world.events.make(event);
    let live = world.membership_live(p);
    world.events.add_or_update(id, live);
    world.events.release(id);
    Ok(())
}

struct SleepEvent {
    player: PlayerId,
    bed: bool,
}

impl Body for SleepEvent {
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        let player = world.player_mut(self.player);
        if player.mob.removed || player.sleep_state_fatigue == 0 || !player.sleeping {
            world.stop_event(id);
            return Ok(());
        }
        player.sleep_state_fatigue = (player.sleep_state_fatigue - if self.bed { 42000 } else { 8400 }).max(0);
        let fatigue = player.sleep_state_fatigue;
        send_sleep_fatigue(world, self.player, fatigue)
    }
}

/// `Player.alertQueuedSleepwordCancelledByLogout` (Player.java:1023-1029, UnregisterRequest.java:46): the moderator
/// whose queued word the player still holds is told it logged out.
pub fn alert_queued_sleepword_cancelled_by_logout(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    if let Some(queue) = sleep_draws::queue(world, p) {
        let line = format!("{} logged out!!", world.player(p).username);
        queue.tell_queuer_quest(world, &line)?;
    }
    Ok(())
}

/// `SleepHandler.process` (SleepHandler.java:15-112): "-null-" asks for another word; a generated word is never
/// checked (the "asleep" the authentic clients see stands for it) unless `sleepword_check_generated` says so, a
/// queued or prerendered one whose name gives it is; a right answer, or an unchecked one, wakes the player. A wrong
/// one is told so and another word comes, a second later per wrong answer so far. A queued word's moderator is told
/// of each answer, and the word leaves the queue at a right one or once more than two were wrong (:65-70, :82-92).
pub fn sleep_word(world: &mut GameWorld, p: PlayerId, entered: &str, cx: &mut Cx<'_>) -> Result<(), Fault> {
    if !world.player(p).sleeping {
        return Ok(());
    }
    let sleep = of(world)?;
    let captcha = sleep.captcha();
    let sleep_word = string::trim(entered);
    if string::equals_ignore_case(sleep_word, "-null-") {
        increment_sleep_tries(world, p);
        return guess_again(world, p, &sleep);
    }
    let queue = sleep_draws::queue(world, p);
    let mut know_correct_word = true;
    let mut current = None;
    if let Some(queue) = &queue {
        current = queue.queued();
    } else if captcha.using_prerendered() {
        current = Some(captcha.prerendered(world.player(p).prerendered_sleepword_index)?);
    } else {
        // A generated word's answer checked, a deliberate deviation (design §2, D-sleepword-check).
        know_correct_word = captcha.checks_generated();
    }
    let username = world.player(p).username.clone();
    let correct_word;
    if know_correct_word && (captcha.using_prerendered() || (queue.is_some() && captcha.using_special())) {
        let word = current.as_ref().ok_or_else(Fault::null_pointer)?;
        know_correct_word = word.know_the_correct_word;
        correct_word = Some(if know_correct_word { word.correct_word.clone() } else { "-null-".to_string() });
        if !know_correct_word {
            // The file named is the queued one, and the answer accepted, a deliberate deviation (design §2, U166).
            let file = if captcha.using_prerendered() {
                captcha.prerendered(world.player(p).prerendered_sleepword_index)?.filename.clone()
            } else {
                word.filename.clone()
            };
            let line = format!("{username} guessed !_{sleep_word}_! for filename:: {file}");
            cx.seams.generic_logged(world, p, &line)?;
        }
    } else {
        correct_word = world.player(p).sleepword.clone();
    }
    let told = |guessed: &str| -> Result<String, Fault> {
        let file = &current.as_ref().ok_or_else(Fault::null_pointer)?.filename;
        Ok(format!("@whi@{username} {guessed} guessed @cya@{sleep_word}@whi@ for sleepword @cya@{file}"))
    };
    if correct_word.is_some_and(|w| string::equals_ignore_case(sleep_word, &w)) || !know_correct_word {
        if let Some(queue) = &queue {
            queue.tell_queuer(world, &told("correctly")?)?;
            queue.clear_queued();
        }
        wake_up(world, p, true, false)?;
        let player = world.player_mut(p);
        player.incorrect_sleep_tries = 0;
        // The fatigue expert's stage of tutorial island (SleepHandler.java:74-75).
        if matches!(player.cache.get("tutorial"), Some(CacheValue::Int(85))) {
            player.cache.put("tutorial", CacheValue::Int(86));
        }
        if !world.config.game.want_fatigue {
            handle_exp_toggle(world, p)?;
        }
        return Ok(());
    }
    if let Some(queue) = &queue {
        queue.tell_queuer(world, &told("incorrectly")?)?;
        if world.player(p).incorrect_sleep_tries > 2 {
            queue.clear_queued();
            wake_up(world, p, true, false)?;
            world.player_mut(p).incorrect_sleep_tries = 0;
            return Ok(());
        }
    }
    world.player_mut(p).send(&Outbound::Built(Built { opcode: SLEEPWORD_INCORRECT, payload: Vec::new() }))?;
    increment_sleep_tries(world, p);
    // The moderators' warning and its log row for a wrong answer while no new word waits, not for each answer more
    // while one does, after a wrong answer or a "-null-". A deliberate deviation (design §2, D-sleepword-warnings).
    let player = world.player(p);
    let waiting = player
        .mob
        .attributes
        .get(&WORD_WAITING.to_string())
        .and_then(|v| v.downcast_ref::<EventId>())
        .is_some_and(|&e| world.events.running(e));
    let tries = player.incorrect_sleep_tries;
    if tries > 5 && !waiting {
        if world.config.game.warn_excessive_captcha_failure {
            // World.sendModAnnouncement (World.java:746-752).
            let line = format!("[@cya@SERVER@whi@]: {username} has failed sleeping captcha {tries} times!");
            for other in world.roster.players().to_vec() {
                if world.player(other).is_mod() {
                    items::message(world, other, &line)?;
                }
            }
        }
        cx.seams.generic_logged(world, p, &format!("{username} has failed sleeping captcha {tries} times!"))?;
    }
    guess_again(world, p, &sleep)
}

/// `ActionSender.sendWakeUp` (ActionSender.java:1854-1866): a refreshed player's fatigue becomes the screen's, a
/// startled one keeps its own; then the screen closes.
pub fn wake_up(world: &mut GameWorld, p: PlayerId, success: bool, silent: bool) -> Result<(), Fault> {
    if !silent {
        if success {
            // Player.handleWakeup (Player.java:1669-1672).
            let player = world.player_mut(p);
            player.fatigue = player.sleep_state_fatigue;
            let server_fatigue = player.fatigue;
            player.send(&Outbound::Fatigue(Fatigue { server_fatigue }))?;
            items::message(world, p, "You wake up - feeling refreshed")?;
        } else {
            items::message(world, p, "You are unexpectedly awoken! You still feel tired")?;
        }
    }
    let player = world.player_mut(p);
    player.sleeping = false;
    player.sleep_picture = None;
    player.send(&Outbound::StopSleep(StopSleep {}))
}

/// `Player.incrementSleepTries` (Player.java:1944-1948): counted only on a world with fatigue.
fn increment_sleep_tries(world: &mut GameWorld, p: PlayerId) {
    if world.config.game.want_fatigue {
        world.player_mut(p).incorrect_sleep_tries += 1;
    }
}

/// The "Guess Sleep Word" event: a new word a second per wrong answer on, a `SingleEvent`'s milliseconds as ticks
/// rounded up.
///
/// One waits at a time, and none comes sooner than `sleepword_interval_ticks` after the last word sent. Answers are
/// still read while a word waits: the client takes another before its word comes (mudclient.java:12344-12356).
/// A deliberate deviation (design §2, D-sleepword-rate).
fn guess_again(world: &mut GameWorld, p: PlayerId, sleep: &Sleep) -> Result<(), Fault> {
    let player = world.player(p);
    let hash = player.username_hash;
    let ms = f64::from(player.incorrect_sleep_tries.wrapping_mul(1000));
    let mut ticks = i64::from((ms / f64::from(world.game_tick)).ceil() as i32);
    if let Some(sent) = sent_tick(world, p) {
        // An event counts down before it runs, so a delay of d runs in the pass d - 1 ticks on, this one's for 1.
        ticks = ticks.max(sent + sleep.interval_ticks - world.tick() + 1);
    }
    let event = GameEvent::new(
        Some(MobRef::Player(p)),
        "Guess Sleep Word",
        Dedup::OnePerMob,
        ticks,
        Box::new(GuessAgain { player: p }),
    )
    .of_player(hash);
    let id = world.events.make(event);
    if world.add_made_event(id) {
        // The attribute holds the event from now on, in place of the one it held.
        let before = world.player_mut(p).mob.attributes.put(WORD_WAITING.to_string(), Rc::new(id));
        if let Some(before) = before.as_ref().and_then(|v| v.downcast_ref::<EventId>()) {
            world.events.release(*before);
        }
    } else {
        world.events.release(id);
    }
    Ok(())
}

struct GuessAgain {
    player: PlayerId,
}

impl Body for GuessAgain {
    fn run(&mut self, id: EventId, world: &mut GameWorld) -> Result<(), Fault> {
        world.stop_event(id);
        enter_sleep(world, self.player)
    }
}

/// `SleepHandler.handleExpToggle` (SleepHandler.java:114-121): on a world without fatigue, a sleep toggles
/// experience.
fn handle_exp_toggle(world: &mut GameWorld, p: PlayerId) -> Result<(), Fault> {
    let player = world.player_mut(p);
    let frozen = !player.cache_bool("freezexp", false);
    player.cache.put("freezexp", CacheValue::Bool(frozen));
    player.send(&Outbound::ExperienceToggle(ExperienceToggle { frozen }))?;
    let what = if world.config.custom.want_openpk_points { "points" } else { "experience" };
    let line = if frozen {
        format!("You have @red@DISABLED@whi@ {what} gain!")
    } else {
        format!("You have @gre@ENABLED@whi@ {what} gain!")
    };
    items::message(world, p, &line)
}

fn send_sleep_fatigue(world: &mut GameWorld, p: PlayerId, fatigue: i32) -> Result<(), Fault> {
    let packet = SleepFatigue { server_fatigue: fatigue, custom: fatigue_bytes(fatigue).to_vec() };
    world.player_mut(p).send(&Outbound::SleepFatigue(packet))
}

/// `FatigueStruct` as the custom client reads it (PayloadCustomGenerator.java:365-370).
pub fn fatigue_bytes(fatigue: i32) -> [u8; 4] {
    let low = fatigue / (MAX_FATIGUE / 100);
    let high = fatigue / (MAX_FATIGUE / 750);
    [(low >> 8) as u8, low as u8, (high >> 8) as u8, high as u8]
}
